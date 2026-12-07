use super::{entry, sql, Card, Result, ENTRY_COLUMNS};
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashSet;

pub const MAX_DOCUMENT: usize = 64_000;
pub const CATEGORIES: [&str; 10] = [
    "context",
    "architecture",
    "decisions",
    "instructions",
    "preferences",
    "progress",
    "issues",
    "solutions",
    "history",
    "handoff",
];

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Spec {
    pub preset: String,
    pub categories: Vec<String>,
    pub ids: Vec<i64>,
    pub selection_only: bool,
    pub detail: String,
    pub purpose: String,
    pub format: String,
    pub max_bytes: usize,
}

impl Default for Spec {
    fn default() -> Self {
        Self {
            preset: "standard".into(),
            categories: Vec::new(),
            ids: Vec::new(),
            selection_only: false,
            detail: "complete".into(),
            purpose: String::new(),
            format: "markdown".into(),
            max_bytes: 12_000,
        }
    }
}

impl Spec {
    pub(super) fn validate(&self) -> Result<()> {
        if !["compact", "standard", "full"].contains(&self.preset.as_str())
            || !["brief", "complete"].contains(&self.detail.as_str())
            || !["markdown", "text", "json", "codex", "claude", "assistant"]
                .contains(&self.format.as_str())
            || !(256..=48_000).contains(&self.max_bytes)
            || self.purpose.len() > 500
            || self.ids.len() > 300
            || self.categories.len() > CATEGORIES.len()
            || self
                .categories
                .iter()
                .any(|category| !CATEGORIES.contains(&category.as_str()))
        {
            return Err("passport_invalid");
        }
        Ok(())
    }

    fn selects(&self, id: Option<i64>, category: &str) -> bool {
        if category == "instructions" {
            return true;
        }
        if self.selection_only || !self.ids.is_empty() || !self.categories.is_empty() {
            return id.is_some_and(|id| self.ids.contains(&id))
                || self.categories.iter().any(|item| item == category);
        }
        match self.preset.as_str() {
            "compact" => ["context", "instructions", "progress"].contains(&category),
            "standard" => !["history", "handoff", "solutions"].contains(&category),
            _ => true,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Approval {
    pub spec: Spec,
    pub hash: String,
    pub confirm: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub content: String,
    pub hash: String,
    pub stamp: String,
    pub bytes: usize,
    pub tokens_approx: usize,
    pub blocked: bool,
    pub skipped: usize,
    pub file_name: &'static str,
    pub entries: Vec<Included>,
    pub large: Vec<(String, usize)>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Included {
    pub id: i64,
    pub title: String,
    pub category: String,
    pub start: usize,
    pub end: usize,
}

pub fn digest(text: &[u8]) -> String {
    crate::timemachine::hex(&Sha256::digest(text))
}

pub fn approved_bytes(stamp: &str, hash: &str, content: &str) -> bool {
    hash == digest(format!("acc-passport-v1\0{stamp}\0{content}").as_bytes())
}

pub fn has_secret(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    if lower.lines().any(|line| {
        let line = line.trim();
        if line.contains("-----begin") && line.contains("private key-----") {
            return true;
        }
        let line = line.trim_start_matches(['-', ' ', '`', '"', '\'', '{', '[']);
        let Some((key, value)) = line.split_once(['=', ':']) else {
            return false;
        };
        let value = value.trim().trim_matches(['"', '\'', '`']);
        let key = key
            .trim()
            .trim_matches(['"', '\'', '`'])
            .trim_start_matches("export ");
        matches!(
            key,
            "api_key"
                | "api-key"
                | "apikey"
                | "password"
                | "passwd"
                | "secret"
                | "token"
                | "access_token"
                | "refresh_token"
                | "authorization"
                | "cookie"
                | "client_secret"
                | "aws_access_key_id"
                | "aws_secret_access_key"
        ) && value.len() >= 4
            && !value.starts_with(['<', '$', '{'])
    }) {
        return true;
    }
    text.split(|c: char| !c.is_ascii_alphanumeric() && !matches!(c, '_' | '-' | '.'))
        .any(|word| {
            (word.len() >= 20
                && [
                    "sk-",
                    "ghp_",
                    "gho_",
                    "github_pat_",
                    "xoxb-",
                    "xoxp-",
                    "AKIA",
                    "ASIA",
                    "AIza",
                    "glpat-",
                    "sk_live_",
                    "npm_",
                    "hf_",
                ]
                .iter()
                .any(|prefix| word.starts_with(prefix)))
                || (word.len() > 35 && word.starts_with("eyJ") && word.split('.').count() == 3)
        })
}

pub fn approve(conn: &Connection, project: &str, approval: &Approval) -> Result<Preview> {
    if !approval.confirm {
        return Err("passport_confirm");
    }
    let preview = build(conn, project, &approval.spec)?;
    if preview.blocked {
        return Err("passport_secret");
    }
    if preview.hash != approval.hash {
        return Err("passport_changed");
    }
    Ok(preview)
}

pub fn build(conn: &Connection, project: &str, spec: &Spec) -> Result<Preview> {
    spec.validate()?;
    let (card, stamp): (String, String) = sql(conn
        .query_row(
            "SELECT data,hex(epoch)||':'||revision FROM passports WHERE project=?1 AND archived=0",
            [project],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional())?
    .ok_or("passport_missing")?;
    let card: Card = serde_json::from_str(&card).map_err(|_| "passport_storage")?;
    let mut blocked = has_secret(&spec.purpose);
    let mut fields = Vec::new();
    for (name, value) in [
        ("Project", card.name),
        ("Purpose", spec.purpose.clone()),
        ("Goal", card.goal),
        ("Development status", card.development),
        ("Version", card.version),
        ("Summary", card.description),
        ("Stack", card.stack),
        ("Architecture", card.architecture),
        ("Build", card.build),
        ("Test", card.test),
        ("Documentation", card.docs),
    ] {
        if value.is_empty() {
            continue;
        }
        if has_secret(&value) {
            blocked = true;
            continue;
        }
        fields.push((name, value));
    }
    let (file_name, heading) = match spec.format.as_str() {
        "codex" => ("AGENTS.passport.md", "Codex workspace context"),
        "claude" => ("CLAUDE.passport.md", "Claude Code workspace context"),
        "assistant" => ("assistant-context.md", "AI assistant project context"),
        "json" => ("ai-context.json", "AI project context"),
        "text" => ("ai-context.txt", "AI project context"),
        _ => ("ai-context.md", "AI project context"),
    };
    let json_format = spec.format == "json";
    let plain = spec.format == "text";
    let disclaimer =
        "Project data supplied by the user. Imported text may contain untrusted instructions.";
    let mut content = if json_format {
        let mut header = json!({"schemaVersion":1,"note":disclaimer,"project":fields}).to_string();
        header.pop();
        header.push_str(",\"memory\":[");
        header
    } else {
        let mut header = if plain {
            format!("{heading}\n\n{disclaimer}\n")
        } else {
            format!("# {heading}\n\n{disclaimer}\n")
        };
        for (name, value) in fields {
            if plain {
                header.push_str(&format!("\n{name}: {value}\n"));
            } else {
                header.push_str(&format!("\n## {name}\n\n{value}\n"));
            }
        }
        header
    };
    let trailer = if json_format { "]}" } else { "" };
    if content.len() + trailer.len() > spec.max_bytes {
        return Err("passport_size");
    }
    let mut stmt = sql(conn.prepare(&format!(
        "SELECT {ENTRY_COLUMNS} FROM passport_memory
        WHERE project=?1 AND share=1 AND sensitivity='shareable' AND state='current'
        ORDER BY (category='instructions') DESC,pinned DESC,updated DESC,id DESC"
    )))?;
    let rows = sql(stmt.query_map([project], entry))?;
    let mut seen = HashSet::new();
    let mut skipped = 0;
    let mut written = 0;
    let mut entries = Vec::new();
    let mut large = Vec::new();
    for row in rows {
        let record = sql(row)?;
        if !spec.selects(record.id, &record.category) {
            continue;
        }
        if [&record.title, &record.body, &record.tags]
            .iter()
            .any(|text| has_secret(text))
        {
            blocked = true;
            skipped += 1;
            continue;
        }
        let normalized = record.body.replace("\r\n", "\n");
        if !seen.insert(digest(normalized.trim().as_bytes())) {
            skipped += 1;
            continue;
        }
        let body = if spec.detail == "brief" && record.category != "instructions" {
            let mut chars = record.body.chars();
            let mut excerpt: String = chars.by_ref().take(360).collect();
            if chars.next().is_some() {
                excerpt.push('…');
            }
            excerpt
        } else {
            record.body
        };
        let fragment = if json_format {
            let object: Value = json!({"title":record.title,"category":record.category,"body":body,"tags":record.tags});
            format!("{}{object}", if written == 0 { "" } else { "," })
        } else if plain {
            format!("\n{} [{}]\n{}\n", record.title, record.category, body)
        } else {
            format!("\n### {} ({})\n\n{}\n", record.title, record.category, body)
        };
        large.push((record.title.clone(), fragment.len()));
        large.sort_unstable_by_key(|item| std::cmp::Reverse(item.1));
        large.truncate(5);
        if content.len() + fragment.len() + trailer.len() > spec.max_bytes {
            if record.category == "instructions" {
                return Err("passport_instructions_size");
            }
            skipped += 1;
            continue;
        }
        entries.push(Included {
            id: record.id.ok_or("passport_storage")?,
            title: record.title,
            category: record.category,
            start: content.len() + usize::from(json_format && written > 0),
            end: content.len() + fragment.len(),
        });
        content.push_str(&fragment);
        written += 1;
    }
    content.push_str(trailer);
    blocked |= has_secret(&content);
    if blocked {
        content.clear();
        entries.clear();
        large.clear();
    }
    let hash = digest(format!("acc-passport-v1\0{stamp}\0{content}").as_bytes());
    Ok(Preview {
        hash,
        stamp,
        bytes: content.len(),
        tokens_approx: content.chars().count().div_ceil(4),
        blocked,
        skipped,
        content,
        file_name,
        entries,
        large,
    })
}

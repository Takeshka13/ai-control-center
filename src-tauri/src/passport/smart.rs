use super::{
    build, digest, entry, has_secret, save_card, save_entry, sql, view, Card, Entry, Result, Spec,
    ENTRY_COLUMNS,
};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

pub const ROOT_FILES: [&str; 7] = [
    "README.md",
    "README.ru.md",
    "AGENTS.md",
    "CLAUDE.md",
    "CHANGELOG.md",
    "package.json",
    "Cargo.toml",
];

pub fn allowed(path: &str) -> bool {
    if path.len() > 240 || path.contains(['\\', ':']) || path.chars().any(char::is_control) {
        return false;
    }
    let parts: Vec<_> = path.split('/').collect();
    if parts.iter().any(|part| {
        let lower = part.to_ascii_lowercase();
        part.is_empty()
            || part.starts_with('.')
            || lower.starts_with("secret")
            || lower.contains("credential")
            || lower.contains("password")
            || lower.contains("auth")
            || lower.contains("private")
    }) {
        return false;
    }
    ROOT_FILES
        .iter()
        .any(|name| name.eq_ignore_ascii_case(path))
        || ((2..=3).contains(&parts.len())
            && parts[0].eq_ignore_ascii_case("docs")
            && ["md", "markdown", "txt"].iter().any(|ext| {
                parts
                    .last()
                    .unwrap_or(&"")
                    .rsplit_once('.')
                    .is_some_and(|(_, suffix)| suffix.eq_ignore_ascii_case(ext))
            }))
}

fn category(path: &str) -> &'static str {
    match path.to_ascii_lowercase().as_str() {
        "agents.md" | "claude.md" => "instructions",
        "changelog.md" => "progress",
        "package.json" | "cargo.toml" => "architecture",
        path if path.starts_with("docs/") => "architecture",
        _ => "context",
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Document {
    path: String,
    category: &'static str,
    bytes: Option<usize>,
    status: &'static str,
    token: Option<String>,
    body: Option<String>,
    before: Option<String>,
    checked: Option<i64>,
    imported: Option<i64>,
}

#[derive(Deserialize)]
pub struct Selection {
    pub path: String,
    pub token: String,
    #[serde(default)]
    pub share: bool,
}

struct Previous {
    entry: Option<i64>,
    digest: Option<String>,
    entry_digest: Option<String>,
    checked: i64,
    imported: Option<i64>,
    status: String,
}

fn previous(conn: &Connection, project: &str, path: &str) -> Result<Option<Previous>> {
    sql(conn.query_row("SELECT entry,digest,entry_digest,checked,imported,status FROM passport_sources WHERE project=?1 AND path=?2",
        params![project,path],|r|Ok(Previous{entry:r.get(0)?,digest:r.get(1)?,entry_digest:r.get(2)?,checked:r.get(3)?,imported:r.get(4)?,status:r.get(5)?})).optional())
}

fn linked_note(conn: &Connection, project: &str, prev: Option<&Previous>) -> Result<Option<Entry>> {
    let Some(id) = prev.and_then(|previous| previous.entry) else {
        return Ok(None);
    };
    sql(conn
        .query_row(
            &format!("SELECT {ENTRY_COLUMNS} FROM passport_memory WHERE project=?1 AND id=?2"),
            params![project, id],
            entry,
        )
        .optional())
}

fn fingerprint(note: &Entry) -> String {
    digest(
        json!([
            note.title,
            note.body,
            note.category,
            note.tags,
            note.source,
            note.state,
            note.sensitivity,
            note.share,
            note.pinned
        ])
        .to_string()
        .as_bytes(),
    )
}

fn inspect(
    conn: &Connection,
    project: &str,
    path: &str,
    read: &mut impl FnMut(&str) -> Result<(String, String)>,
    detail: bool,
) -> Result<Document> {
    if !allowed(path) {
        return Err("passport_file");
    }
    let previous = previous(conn, project, path)?;
    let mut doc = Document {
        path: path.into(),
        category: category(path),
        bytes: None,
        status: "unavailable",
        token: None,
        body: None,
        before: None,
        checked: previous.as_ref().map(|p| p.checked),
        imported: previous.as_ref().and_then(|p| p.imported),
    };
    match read(path) {
        Ok((source, body))
            if source.eq_ignore_ascii_case(path)
                && !body.trim().is_empty()
                && !has_secret(&body) =>
        {
            let hash = digest(body.as_bytes());
            doc.bytes = Some(body.len());
            let note = linked_note(conn, project, previous.as_ref())?;
            doc.status = match &previous {
                Some(prev) if prev.digest.as_ref() == Some(&hash) && note.is_some() => "current",
                Some(prev) if prev.imported.is_some() => "changed",
                _ => "new",
            };
            doc.token = Some(digest(
                json!([
                    project,
                    path,
                    hash,
                    previous.as_ref().and_then(|p| p.digest.as_ref()),
                    note.as_ref().map(fingerprint)
                ])
                .to_string()
                .as_bytes(),
            ));
            if detail {
                doc.before = note.map(|n| n.body);
                doc.body = Some(body);
            }
        }
        Ok(_) => doc.status = "blocked",
        Err("passport_source_missing") => {
            doc.status = if previous
                .as_ref()
                .is_some_and(|p| p.status == "missingReviewed")
            {
                "missingReviewed"
            } else {
                "missing"
            }
        }
        Err(_) => {}
    }
    Ok(doc)
}

pub fn scan(
    conn: &mut Connection,
    project: &str,
    names: Vec<String>,
    mut read: impl FnMut(&str) -> Result<(String, String)>,
) -> Result<Value> {
    let tx = sql(conn.transaction_with_behavior(TransactionBehavior::Immediate))?;
    let mut query=sql(tx.prepare("SELECT path FROM passport_sources WHERE project=?1 AND imported IS NOT NULL ORDER BY path LIMIT 128"))?;
    let rows = sql(query.query_map([project], |row| row.get::<_, String>(0)))?;
    let mut paths = sql(rows.collect::<rusqlite::Result<BTreeSet<_>>>())?;
    drop(query);
    paths.extend(names);
    let mut docs = Vec::new();
    let mut metadata = BTreeMap::new();
    let exists: bool = sql(tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM passports WHERE project=?1)",
        [project],
        |row| row.get(0),
    ))?;
    if exists {
        sql(tx.execute(
            "DELETE FROM passport_sources WHERE project=?1 AND imported IS NULL",
            [project],
        ))?;
    }
    for path in paths {
        let prefill = matches!(
            path.as_str(),
            "README.md" | "README.ru.md" | "package.json" | "Cargo.toml"
        );
        let mut doc = inspect(&tx, project, &path, &mut read, prefill)?;
        if doc.imported.is_none() && doc.token.is_none() {
            continue;
        }
        if prefill {
            if let Some(text) = doc.body.take() {
                metadata.insert(path.clone(), text);
            }
            doc.before = None;
        }
        if exists {
            sql(tx.execute("INSERT INTO passport_sources(project,path,checked,status) VALUES(?1,?2,unixepoch(),?3)
                ON CONFLICT(project,path) DO UPDATE SET checked=excluded.checked,status=excluded.status",params![project,path,doc.status]))?;
        }
        docs.push(doc);
    }
    sql(tx.commit())?;
    Ok(json!({"documents":docs,"fields":suggestions(&metadata)}))
}

pub fn document(
    conn: &Connection,
    project: &str,
    path: &str,
    mut read: impl FnMut(&str) -> Result<(String, String)>,
) -> Result<Value> {
    Ok(json!(inspect(conn, project, path, &mut read, true)?))
}

pub fn keep_missing(
    conn: &Connection,
    project: &str,
    path: &str,
    mut read: impl FnMut(&str) -> Result<(String, String)>,
) -> Result<Value> {
    let doc = inspect(conn, project, path, &mut read, false)?;
    if doc.status != "missing" || doc.imported.is_none() {
        return Err("passport_changed");
    }
    sql(conn.execute(
        "UPDATE passport_sources SET status='missingReviewed',checked=unixepoch()
        WHERE project=?1 AND path=?2 AND imported IS NOT NULL",
        params![project, path],
    ))?;
    Ok(Value::Null)
}

pub fn apply(
    conn: &mut Connection,
    project: &str,
    card: Option<Card>,
    selection: Vec<Selection>,
    mut read: impl FnMut(&str) -> Result<(String, String)>,
) -> Result<Value> {
    if selection.len() > 32 {
        return Err("passport_invalid");
    }
    let tx = sql(conn.transaction_with_behavior(TransactionBehavior::Immediate))?;
    if let Some(card) = card {
        if view(&tx, project)? != Value::Null {
            return Err("passport_changed");
        }
        save_card(&tx, project, &card)?;
    }
    for item in selection {
        let doc = inspect(&tx, project, &item.path, &mut read, true)?;
        if doc.token.as_ref() != Some(&item.token) || !matches!(doc.status, "new" | "changed") {
            return Err("passport_changed");
        }
        let body = doc.body.ok_or("passport_file")?;
        let previous = previous(&tx, project, &item.path)?;
        let unchanged = linked_note(&tx, project, previous.as_ref())?.filter(|note| {
            previous.as_ref().and_then(|p| p.entry_digest.as_ref()) == Some(&fingerprint(note))
        });
        let path = item.path;
        let mut note = Entry {
            id: unchanged.and_then(|n| n.id),
            category: category(&path).into(),
            title: path.chars().take(48).collect(),
            body,
            tags: String::new(),
            source: path.clone(),
            state: if item.share { "current" } else { "review" }.into(),
            sensitivity: if item.share { "shareable" } else { "private" }.into(),
            share: item.share,
            pinned: false,
            created: 0,
            updated: 0,
        };
        let entry = save_entry(&tx, project, &note)?;
        note.id = Some(entry);
        sql(tx.execute("INSERT INTO passport_sources VALUES(?1,?2,?3,?4,?5,unixepoch(),unixepoch(),'current')
            ON CONFLICT(project,path) DO UPDATE SET entry=excluded.entry,digest=excluded.digest,entry_digest=excluded.entry_digest,
            checked=excluded.checked,imported=excluded.imported,status=excluded.status",
            params![project,path,entry,digest(note.body.as_bytes()),fingerprint(&note)]))?;
    }
    let count: i64 = sql(tx.query_row(
        "SELECT count(*) FROM passport_sources WHERE project=?1 AND imported IS NOT NULL",
        [project],
        |row| row.get(0),
    ))?;
    if count > 128 {
        return Err("passport_limit");
    }
    let value = view(&tx, project)?;
    sql(tx.commit())?;
    Ok(value)
}

fn suggestions(documents: &BTreeMap<String, String>) -> BTreeMap<&'static str, Value> {
    let mut fields = BTreeMap::new();
    let mut suggest = |key, value: &str, source: &str| {
        let value = value.trim();
        if !value.is_empty()
            && value.len() <= if key == "name" { 160 } else { 2000 }
            && !has_secret(value)
        {
            fields
                .entry(key)
                .or_insert_with(|| json!({"value":value,"source":source}));
        }
    };
    if let Some(package) = documents
        .get("package.json")
        .and_then(|text| serde_json::from_str::<Value>(text).ok())
    {
        for field in ["name", "version", "description"] {
            if let Some(value) = package[field].as_str() {
                suggest(field, value, "package.json");
            }
        }
        if !documents.contains_key("Cargo.toml") {
            suggest("stack", "Node.js", "package.json");
        }
        for (field, command) in [("build", "npm run build"), ("test", "npm test")] {
            if package["scripts"][field].as_str().is_some() {
                suggest(field, command, "package.json");
            }
        }
    }
    if let Some(cargo) = documents
        .get("Cargo.toml")
        .and_then(|text| toml::from_str::<toml::Value>(text).ok())
    {
        if let Some(package) = cargo.get("package") {
            for field in ["name", "version", "description"] {
                if let Some(value) = package.get(field).and_then(toml::Value::as_str) {
                    suggest(field, value, "Cargo.toml");
                }
            }
            suggest(
                "stack",
                if documents.contains_key("package.json") {
                    "Node.js, Rust"
                } else {
                    "Rust"
                },
                "Cargo.toml",
            );
            suggest("build", "cargo build", "Cargo.toml");
            suggest("test", "cargo test", "Cargo.toml");
        }
    }
    for source in ["README.md", "README.ru.md"] {
        if let Some(text) = documents.get(source) {
            if let Some(title) = text.lines().find_map(|line| line.strip_prefix("# ")) {
                suggest("name", title, source);
            }
            if let Some(summary) = text
                .lines()
                .skip_while(|line| !line.starts_with("# "))
                .skip(1)
                .find(|line| {
                    line.trim()
                        .chars()
                        .next()
                        .is_some_and(char::is_alphanumeric)
                })
            {
                suggest("description", summary, source);
            }
            suggest("docs", source, source);
        }
    }
    fields
}

pub fn recommend(
    conn: &Connection,
    project: &str,
    goal: &str,
    kind: &str,
    target: &str,
) -> Result<Value> {
    if goal.trim().is_empty() || goal.len() > 500 || has_secret(goal) {
        return Err("passport_invalid");
    }
    let categories = match kind {
        "fix" => ["issues", "solutions", "architecture"],
        "architecture" => ["architecture", "decisions", "context"],
        "review" => ["decisions", "issues", "architecture"],
        "docs" => ["architecture", "context", "progress"],
        "continue" => ["progress", "handoff", "context"],
        _ => return Err("passport_invalid"),
    };
    let format = match target {
        "codex" => "codex",
        "claude" => "claude",
        "other" => "assistant",
        _ => return Err("passport_invalid"),
    };
    let words = goal
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| word.chars().count() > 2)
        .take(16)
        .map(|word| format!("\"{word}\"*"))
        .collect::<Vec<_>>()
        .join(" OR ");
    let mut query=sql(conn.prepare("WITH matches AS (SELECT rowid,rank FROM passport_search WHERE passport_search MATCH ?2)
        SELECT m.id,m.title,m.category,m.pinned,hits.rowid IS NOT NULL FROM passport_memory m
        LEFT JOIN matches hits ON hits.rowid=m.id WHERE project=?1 AND state='current' AND share=1 AND sensitivity='shareable'
        ORDER BY (category='instructions') DESC,(hits.rowid IS NOT NULL) DESC,pinned DESC,(category IN (?3,?4,?5)) DESC,hits.rank,updated DESC,id DESC LIMIT 20"))?;
    let terms = if words.is_empty() {
        "\"__no_passport_match__\"".to_owned()
    } else {
        words
    };
    let matches = sql(sql(query.query_map(
        params![project, terms, categories[0], categories[1], categories[2]],
        |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, bool>(3)?,
                r.get::<_, bool>(4)?,
            ))
        },
    ))?
    .collect::<rusqlite::Result<Vec<_>>>())?;
    let ids = matches
        .iter()
        .filter(|(_, _, category, pin, fts)| {
            category != "instructions" && (*pin || *fts || categories.contains(&category.as_str()))
        })
        .take(10)
        .map(|row| row.0)
        .collect();
    let spec = Spec {
        format: format.into(),
        purpose: goal.trim().into(),
        selection_only: true,
        ids,
        ..Spec::default()
    };
    let preview = build(conn, project, &spec)?;
    let selected = preview
        .entries
        .iter()
        .map(|row| {
            let reason = if row.category == "instructions" {
                "instruction"
            } else {
                match matches.iter().find(|item| item.0 == row.id) {
                    Some((_, _, _, _, true)) => "match",
                    Some((_, _, _, true, _)) => "pinned",
                    _ => "category",
                }
            };
            json!({"title":row.title,"id":row.id,"reason":reason})
        })
        .collect::<Vec<_>>();
    let (private,eligible):(i64,i64)=sql(conn.query_row("SELECT count(CASE WHEN share=0 OR sensitivity<>'shareable' THEN 1 END),
        count(CASE WHEN share=1 AND sensitivity='shareable' AND state='current' THEN 1 END) FROM passport_memory WHERE project=?1",
        [project],|r|Ok((r.get(0)?,r.get(1)?))))?;
    Ok(
        json!({"spec":spec,"preview":preview,"selected":selected,"private":private,"excluded":eligible.saturating_sub(selected.len() as i64)}),
    )
}

pub fn last_run(conn: &Connection, project: &str) -> Result<Value> {
    Ok(sql(conn.query_row("SELECT r.id,j.name,r.result,r.ended_at FROM scheduler_runs r JOIN scheduler_jobs j ON j.id=r.job
        WHERE j.project=?1 AND r.status='completed' AND r.ended_at IS NOT NULL AND length(r.result)>0 ORDER BY r.ended_at DESC,r.id DESC LIMIT 1",
        [project],|row|Ok(json!({"id":row.get::<_,i64>(0)?,"name":row.get::<_,String>(1)?,"result":row.get::<_,String>(2)?,"ended":row.get::<_,i64>(3)?}))).optional())?.unwrap_or(Value::Null))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db() -> Connection {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(
            "PRAGMA foreign_keys=ON; CREATE TABLE scheduler_jobs(id INTEGER PRIMARY KEY);",
        )
        .unwrap();
        super::super::migrate(&db).unwrap();
        db
    }

    fn card() -> Card {
        Card {
            name: "Field Notebook".into(),
            ..Card::default()
        }
    }

    fn selected(value: &Value, share: bool) -> Selection {
        Selection {
            path: value["path"].as_str().unwrap().into(),
            token: value["token"].as_str().unwrap().into(),
            share,
        }
    }

    #[test]
    fn setup_suggests_source_bound_metadata_and_imports_only_selected_documents() {
        let mut db = db();
        let sources = BTreeMap::from([
            ("README.md", "# Field Notebook\n\nTrack field observations."),
            (
                "Cargo.toml",
                "[package]\nname = 'field-notebook'\nversion = '0.2.0'",
            ),
            ("docs/architecture.md", "UTF-8 layout · архитектура"),
        ]);
        let read = |path: &str| Ok((path.into(), sources[path].into()));
        let found = scan(
            &mut db,
            "p",
            sources.keys().map(|name| (*name).into()).collect(),
            read,
        )
        .unwrap();
        assert_eq!(found["fields"]["version"]["value"], "0.2.0");
        assert_eq!(found["fields"]["description"]["source"], "README.md");
        assert_eq!(found["fields"]["test"]["value"], "cargo test");
        assert!(found["documents"]
            .as_array()
            .unwrap()
            .iter()
            .all(|doc| doc["body"].is_null()));
        let doc = found["documents"]
            .as_array()
            .unwrap()
            .iter()
            .find(|doc| doc["path"] == "README.md")
            .unwrap();
        let saved = apply(&mut db, "p", Some(card()), vec![selected(doc, false)], read).unwrap();
        assert_eq!(saved["documents"], 1);
        assert_eq!(saved["total"], 1);
        assert_eq!(saved["review"], 1);
        assert_eq!(view(&db, "other").unwrap(), Value::Null);
    }

    #[test]
    fn refresh_rejects_stale_preview_and_keeps_manual_edits_and_missing_notes() {
        let mut db = db();
        let fixture = |text: &'static str| move |path: &str| Ok((path.into(), text.into()));
        let initial = document(&db, "p", "README.md", fixture("Original")).unwrap();
        apply(
            &mut db,
            "p",
            Some(card()),
            vec![selected(&initial, false)],
            fixture("Original"),
        )
        .unwrap();
        let mut note = linked_note(&db, "p", previous(&db, "p", "README.md").unwrap().as_ref())
            .unwrap()
            .unwrap();
        note.body = "My manual annotation".into();
        save_entry(&db, "p", &note).unwrap();
        let change = document(&db, "p", "README.md", fixture("Reviewed change")).unwrap();
        assert_eq!(change["status"], "changed");
        assert_eq!(change["before"], "My manual annotation");
        assert_eq!(
            apply(
                &mut db,
                "p",
                None,
                vec![selected(&change, false)],
                fixture("Edited after review")
            ),
            Err("passport_changed")
        );
        assert_eq!(
            apply(
                &mut db,
                "p",
                None,
                vec![selected(&change, false)],
                fixture("Reviewed change")
            )
            .unwrap()["total"],
            2
        );
        let missing = |_: &str| Err("passport_source_missing");
        assert_eq!(
            document(&db, "p", "README.md", missing).unwrap()["status"],
            "missing"
        );
        keep_missing(&db, "p", "README.md", missing).unwrap();
        assert_eq!(
            document(&db, "p", "README.md", missing).unwrap()["status"],
            "missingReviewed"
        );
        assert_eq!(view(&db, "p").unwrap()["total"], 2);
    }

    #[test]
    fn recommendation_prioritizes_approved_instructions_and_excludes_private_or_foreign_notes() {
        let db = db();
        save_card(&db, "p", &card()).unwrap();
        save_card(&db, "other", &card()).unwrap();
        for (project, title, category, allowed) in [
            ("p", "File policy", "instructions", true),
            ("p", "Calibration", "architecture", true),
            ("p", "Private calibration", "architecture", false),
            ("other", "Foreign calibration", "architecture", true),
        ] {
            save_entry(
                &db,
                project,
                &Entry {
                    id: None,
                    category: category.into(),
                    title: title.into(),
                    body: format!("{title} details."),
                    tags: String::new(),
                    source: String::new(),
                    state: "current".into(),
                    sensitivity: if allowed { "shareable" } else { "private" }.into(),
                    share: allowed,
                    pinned: false,
                    created: 0,
                    updated: 0,
                },
            )
            .unwrap();
        }
        let result = recommend(&db, "p", "Review calibration", "review", "codex").unwrap();
        assert_eq!(result["selected"][0]["reason"], "instruction");
        assert_eq!(result["selected"][1]["reason"], "match");
        let text = result["preview"]["content"].as_str().unwrap();
        assert!(!text.contains("Private calibration"));
        assert!(!text.contains("Foreign calibration"));
        assert_eq!(result["private"], 1);
    }

    #[test]
    fn import_blocks_credentials_and_paths_outside_the_allowlist() {
        let db = db();
        for path in [
            "../README.md",
            "docs/.private/file.md",
            "docs/credentials.md",
            "docs/file.md:stream",
            "docs/src/deep/file.md",
            "src/README.md",
        ] {
            assert!(!allowed(path), "{path}");
        }
        let blocked = document(&db, "p", "AGENTS.md", |path| {
            Ok((path.into(), "Authorization: Bearer synthetic-secret".into()))
        })
        .unwrap();
        assert_eq!(blocked["status"], "blocked");
        assert_eq!(blocked["body"], Value::Null);
        assert_eq!(blocked["token"], Value::Null);
    }

    #[test]
    fn handoff_offers_only_completed_results_for_the_selected_project() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE scheduler_jobs(id INTEGER PRIMARY KEY,project TEXT,name TEXT);
            CREATE TABLE scheduler_runs(id INTEGER PRIMARY KEY,job INTEGER,status TEXT,result TEXT,ended_at INTEGER);
            INSERT INTO scheduler_jobs VALUES(1,'field-notes','Review the sync queue'),(2,'other-project','Unrelated task');
            INSERT INTO scheduler_runs VALUES(1,1,'completed','Queue behavior verified',1000),
            (2,1,'failed','Unverified output',2000),(3,2,'completed','Unrelated result',3000);").unwrap();
        assert_eq!(
            last_run(&db, "field-notes").unwrap()["result"],
            "Queue behavior verified"
        );
        assert_eq!(last_run(&db, "missing").unwrap(), Value::Null);
    }
}

mod bundle;
#[cfg(test)]
mod tests;

pub use bundle::{approve, approved_bytes, build, Approval, Preview, Spec, MAX_DOCUMENT};
use bundle::{digest, has_secret, CATEGORIES};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{path::Path, time::Duration};

pub type Result<T> = std::result::Result<T, &'static str>;

pub fn sql<T>(result: rusqlite::Result<T>) -> Result<T> {
    result.map_err(|_| "passport_storage")
}

pub fn migrate(conn: &Connection) -> Result<()> {
    sql(conn.execute_batch(include_str!("schema.sql")))
}

pub fn open(path: &Path) -> Result<Connection> {
    let mut conn = sql(Connection::open(path))?;
    sql(conn.busy_timeout(Duration::from_secs(2)))?;
    sql(conn.execute_batch("PRAGMA foreign_keys=ON;"))?;
    let installed: bool = sql(conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE name='passport_invalidate_delete')",
        [],
        |row| row.get(0),
    ))?;
    if !installed {
        let tx = sql(conn.transaction_with_behavior(TransactionBehavior::Immediate))?;
        migrate(&tx)?;
        sql(tx.commit())?;
    }
    Ok(conn)
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Card {
    name: String,
    description: String,
    goal: String,
    stack: String,
    architecture: String,
    version: String,
    development: String,
    build: String,
    test: String,
    docs: String,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: Option<i64>,
    pub category: String,
    pub title: String,
    pub body: String,
    pub tags: String,
    pub source: String,
    pub state: String,
    pub sensitivity: String,
    pub share: bool,
    pub pinned: bool,
    #[serde(default)]
    pub created: i64,
    #[serde(default)]
    pub updated: i64,
}

const ENTRY_COLUMNS: &str =
    "id,category,title,body,tags,source,state,sensitivity,share,pinned,created,updated";

fn entry(row: &rusqlite::Row<'_>) -> rusqlite::Result<Entry> {
    Ok(Entry {
        id: row.get(0)?,
        category: row.get(1)?,
        title: row.get(2)?,
        body: row.get(3)?,
        tags: row.get(4)?,
        source: row.get(5)?,
        state: row.get(6)?,
        sensitivity: row.get(7)?,
        share: row.get(8)?,
        pinned: row.get(9)?,
        created: row.get(10)?,
        updated: row.get(11)?,
    })
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum Action {
    View,
    Save {
        card: Card,
    },
    Archive {
        archived: bool,
    },
    Delete {
        confirm: bool,
    },
    Search {
        query: String,
        category: String,
        state: String,
        page: u32,
    },
    SaveEntry {
        entry: Entry,
    },
    DeleteEntry {
        id: i64,
        confirm: bool,
    },
    Build {
        spec: Spec,
    },
    Export {
        approval: Approval,
    },
    SavePreset {
        name: String,
        spec: Spec,
    },
    DeletePreset {
        name: String,
    },
}

pub fn execute(conn: &mut Connection, project: &str, action: Action) -> Result<Value> {
    let behavior = match action {
        Action::View | Action::Search { .. } | Action::Build { .. } | Action::Export { .. } => {
            TransactionBehavior::Deferred
        }
        _ => TransactionBehavior::Immediate,
    };
    let tx = sql(conn.transaction_with_behavior(behavior))?;
    let value = match action {
        Action::View => view(&tx, project)?,
        Action::Save { card } => {
            let data = serde_json::to_string(&card).map_err(|_| "passport_invalid")?;
            if card.name.trim().is_empty() || card.name.len() > 160 || data.len() > 24_000 {
                return Err("passport_invalid");
            }
            sql(tx.execute("INSERT INTO passports(project,data) VALUES(?1,?2)
                ON CONFLICT(project) DO UPDATE SET data=excluded.data,revision=revision+1,updated=unixepoch()", params![project,data]))?;
            view(&tx, project)?
        }
        Action::Archive { archived } => {
            changed(sql(tx.execute("UPDATE passports SET archived=?2,revision=revision+1,updated=unixepoch() WHERE project=?1", params![project,archived]))?)?;
            view(&tx, project)?
        }
        Action::Delete { confirm: true } => {
            changed(sql(
                tx.execute("DELETE FROM passports WHERE project=?1", [project])
            )?)?;
            Value::Null
        }
        Action::Search {
            query,
            category,
            state,
            page,
        } => search(&tx, project, &query, &category, &state, page)?,
        Action::SaveEntry { entry } => json!({ "id": save_entry(&tx, project, &entry)? }),
        Action::DeleteEntry { id, confirm: true } => {
            changed(sql(tx.execute(
                "DELETE FROM passport_memory WHERE project=?1 AND id=?2",
                params![project, id],
            ))?)?;
            touch(&tx, project)?;
            Value::Null
        }
        Action::Build { spec } => json!(build(&tx, project, &spec)?),
        Action::Export { approval } => json!(approve(&tx, project, &approval)?),
        Action::SavePreset { name, spec } => {
            spec.validate()?;
            if name.trim().is_empty() || name.len() > 100 {
                return Err("passport_invalid");
            }
            if sql(tx.execute("INSERT INTO passport_presets(project,name,spec)
                SELECT ?1,?2,?3 WHERE EXISTS(SELECT 1 FROM passport_presets WHERE project=?1 AND name=?2)
                OR (SELECT count(*) FROM passport_presets WHERE project=?1)<30
                ON CONFLICT(project,name) DO UPDATE SET spec=excluded.spec",
                params![project,name,json!(spec).to_string()]))? == 0 { return Err("passport_limit"); }
            view(&tx, project)?
        }
        Action::DeletePreset { name } => {
            sql(tx.execute(
                "DELETE FROM passport_presets WHERE project=?1 AND name=?2",
                params![project, name],
            ))?;
            view(&tx, project)?
        }
        _ => return Err("passport_confirm"),
    };
    sql(tx.commit())?;
    Ok(value)
}

fn changed(changes: usize) -> Result<()> {
    if changes == 1 {
        Ok(())
    } else {
        Err("passport_missing")
    }
}

fn view(conn: &Connection, project: &str) -> Result<Value> {
    let card = sql(conn
        .query_row(
            "SELECT data,archived,updated FROM passports WHERE project=?1",
            [project],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, bool>(1)?,
                    row.get::<_, i64>(2)?,
                ))
            },
        )
        .optional())?;
    let Some((card, archived, updated)) = card else {
        return Ok(Value::Null);
    };
    let (total, review): (i64,i64) = sql(conn.query_row(
        "SELECT count(*),count(CASE WHEN state='review' THEN 1 END) FROM passport_memory WHERE project=?1",
        [project], |row| Ok((row.get(0)?,row.get(1)?))))?;
    let mut presets =
        sql(conn.prepare("SELECT name,spec FROM passport_presets WHERE project=?1 ORDER BY name"))?;
    let presets = sql(sql(presets.query_map([project], |row| {
        let spec: String = row.get(1)?;
        Ok(json!({ "name":row.get::<_,String>(0)?, "spec":serde_json::from_str::<Value>(&spec).unwrap_or_default() }))
    }))?.collect::<rusqlite::Result<Vec<_>>>())?;
    let card: Card = serde_json::from_str(&card).map_err(|_| "passport_storage")?;
    Ok(
        json!({ "card":card,"archived":archived,"updated":updated,"total":total,"review":review,"presets":presets }),
    )
}

fn touch(conn: &Connection, project: &str) -> Result<()> {
    changed(sql(conn.execute("UPDATE passports SET revision=revision+1,updated=unixepoch() WHERE project=?1 AND archived=0", [project]))?)
}

fn save_entry(conn: &Connection, project: &str, record: &Entry) -> Result<i64> {
    if !CATEGORIES.contains(&record.category.as_str())
        || record.title.trim().is_empty()
        || record.title.len() > 200
        || record.body.trim().is_empty()
        || record.body.len() > MAX_DOCUMENT
        || record.tags.len() > 512
        || record.source.len() > 2048
        || !["current", "review", "stale", "archived"].contains(&record.state.as_str())
        || !["shareable", "private", "secret"].contains(&record.sensitivity.as_str())
    {
        return Err("passport_invalid");
    }
    touch(conn, project)?;
    let values = params![
        project,
        record.category,
        record.title,
        record.body,
        record.tags,
        record.source,
        digest(record.body.as_bytes()),
        record.state,
        record.sensitivity,
        record.share,
        record.pinned,
        record.id
    ];
    match record.id {
        Some(id) => {
            changed(sql(conn.execute("UPDATE passport_memory SET category=?2,title=?3,body=?4,tags=?5,source=?6,digest=?7,state=?8,sensitivity=?9,share=?10,pinned=?11,updated=unixepoch() WHERE project=?1 AND id=?12", values))?)?;
            Ok(id)
        }
        None => {
            let count: i64 = sql(conn.query_row(
                "SELECT count(*) FROM passport_memory WHERE project=?1",
                [project],
                |row| row.get(0),
            ))?;
            if count >= 2000 {
                return Err("passport_limit");
            }
            sql(conn.execute("INSERT INTO passport_memory(project,category,title,body,tags,source,digest,state,sensitivity,share,pinned) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)", &values[..11]))?;
            Ok(conn.last_insert_rowid())
        }
    }
}

fn search(
    conn: &Connection,
    project: &str,
    query: &str,
    category: &str,
    state: &str,
    page: u32,
) -> Result<Value> {
    let terms = query.chars().take(256).collect::<String>();
    let query = terms
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .take(12)
        .map(|s| format!("\"{s}\"*"))
        .collect::<Vec<_>>()
        .join(" AND ");
    let filter = if query.is_empty() {
        "?4=''"
    } else {
        "id IN (SELECT rowid FROM passport_search WHERE passport_search MATCH ?4)"
    };
    let mut stmt = sql(conn.prepare(&format!(
        "SELECT {ENTRY_COLUMNS} FROM passport_memory WHERE
        project=?1 AND (?2='' OR category=?2) AND (?3='' OR state=?3) AND {filter}
        ORDER BY pinned DESC,updated DESC,id DESC LIMIT 25 OFFSET ?5"
    )))?;
    let mut records = sql(sql(stmt.query_map(
        params![project, category, state, query, page.min(100) * 24],
        entry,
    ))?
    .collect::<rusqlite::Result<Vec<_>>>())?;
    let more = records.len() > 24;
    records.truncate(24);
    Ok(json!({"records":records,"more":more}))
}

pub fn import_review(conn: &Connection, project: &str, source: &str, text: &str) -> Result<Value> {
    if text.trim().is_empty() || text.len() > MAX_DOCUMENT {
        return Err("passport_invalid");
    }
    if has_secret(text) {
        return Err("passport_secret");
    }
    let file_digest = digest(text.as_bytes());
    let duplicates = sql(conn.query_row(
        "SELECT count(*) FROM passport_memory WHERE project=?1 AND (digest=?2 OR source=?3)",
        params![project, file_digest, source],
        |row| row.get::<_, i64>(0),
    ))?;
    let hash = digest(format!("{source}\0{text}").as_bytes());
    Ok(json!({"source":source,"body":text,"hash":hash,"duplicates":duplicates}))
}

pub fn import(
    conn: &mut Connection,
    project: &str,
    source: &str,
    text: &str,
    hash: &str,
    mode: &str,
) -> Result<Value> {
    let tx = sql(conn.transaction_with_behavior(TransactionBehavior::Immediate))?;
    let preview = import_review(&tx, project, source, text)?;
    if preview["hash"] != hash {
        return Err("passport_changed");
    }
    let id = sql(tx
        .query_row(
            "SELECT id FROM passport_memory WHERE project=?1 AND (digest=?2 OR source=?3)
        ORDER BY (source=?3) DESC,id DESC LIMIT 1",
            params![project, digest(text.as_bytes()), source],
            |row| row.get(0),
        )
        .optional())?;
    let id = match mode {
        "skip" if id.is_some() => return Ok(Value::Null),
        "update" if id.is_some() => id,
        "separate" => None,
        _ => return Err("passport_confirm"),
    };
    let title = source
        .rsplit('/')
        .next()
        .unwrap_or(source)
        .chars()
        .take(60)
        .collect();
    let id = save_entry(
        &tx,
        project,
        &Entry {
            id,
            title,
            source: source.into(),
            body: text.into(),
            category: "context".into(),
            tags: String::new(),
            state: "review".into(),
            sensitivity: "private".into(),
            share: false,
            pinned: false,
            created: 0,
            updated: 0,
        },
    )?;
    sql(tx.commit())?;
    Ok(json!({"id":id}))
}

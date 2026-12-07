use super::{
    build,
    bundle::{digest, Included},
    sql, Preview, Result, Spec,
};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

const META: &str = "v.id,v.project,v.format,v.preset,v.digest,v.bytes,v.tokens,v.created,
 EXISTS(SELECT 1 FROM scheduler_context WHERE version=v.id)";

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Version {
    pub id: i64,
    project: String,
    format: String,
    preset: String,
    hash: String,
    bytes: i64,
    tokens_approx: i64,
    created: i64,
    linked: bool,
    status: &'static str,
}

fn metadata(row: &rusqlite::Row<'_>) -> rusqlite::Result<Version> {
    Ok(Version {
        id: row.get(0)?,
        project: row.get(1)?,
        format: row.get(2)?,
        preset: row.get(3)?,
        hash: row.get(4)?,
        bytes: row.get(5)?,
        tokens_approx: row.get(6)?,
        created: row.get(7)?,
        linked: row.get(8)?,
        status: "approved",
    })
}

pub fn record(conn: &Connection, project: &str, spec: &Spec, preview: &Preview) -> Result<i64> {
    if preview.blocked || preview.content.is_empty() {
        return Err("passport_secret");
    }
    let digest = digest(preview.content.as_bytes());
    let entries = serde_json::to_string(&preview.entries).map_err(|_| "passport_storage")?;
    let id = sql(conn
        .query_row(
            "SELECT id FROM passport_version WHERE project=?1 AND hash=?2 AND format=?3
        AND preset=?4 AND entries=?5 AND created>=unixepoch()-7776000 ORDER BY id DESC LIMIT 1",
            params![project, preview.hash, spec.format, spec.preset, entries],
            |row| row.get::<_, i64>(0),
        )
        .optional())?;
    if let Some(id) = id {
        return Ok(id);
    }
    sql(conn.execute(
        "INSERT OR IGNORE INTO passport_package_body VALUES(?1,?2,?3)",
        params![project, digest, preview.content],
    ))?;
    sql(conn.execute(
        "INSERT INTO passport_version(project,digest,stamp,hash,format,preset,bytes,tokens,entries)
        VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
        params![
            project,
            digest,
            preview.stamp,
            preview.hash,
            spec.format,
            spec.preset,
            preview.bytes as i64,
            preview.tokens_approx as i64,
            entries
        ],
    ))?;
    let id = conn.last_insert_rowid();
    prune(conn, Some(project))?;
    Ok(id)
}

pub fn prune(conn: &Connection, project: Option<&str>) -> Result<()> {
    sql(conn.execute("DELETE FROM passport_version WHERE (?1 IS NULL OR project=?1)
        AND created<unixepoch()-7776000 AND NOT EXISTS(SELECT 1 FROM scheduler_context WHERE version=passport_version.id)",
        [project]))?;
    if let Some(project) = project {
        sql(conn.execute("DELETE FROM passport_version WHERE id IN (SELECT id FROM passport_version v WHERE project=?1
            AND NOT EXISTS(SELECT 1 FROM scheduler_context WHERE version=v.id) ORDER BY id DESC LIMIT -1 OFFSET 30)", [project]))?;
    }
    collect(conn)
}

fn collect(conn: &Connection) -> Result<()> {
    sql(conn.execute(
        "DELETE FROM passport_package_body AS b WHERE NOT EXISTS(
        SELECT 1 FROM passport_version v WHERE v.project=b.project AND v.digest=b.digest)",
        [],
    ))?;
    Ok(())
}

pub fn list(conn: &Connection, project: &str) -> Result<Value> {
    let mut stmt = sql(conn.prepare(&format!("SELECT {META} FROM passport_version v WHERE project=?1
        AND (created>=unixepoch()-7776000 OR EXISTS(SELECT 1 FROM scheduler_context WHERE version=v.id))
        ORDER BY id DESC LIMIT 280")))?;
    let versions =
        sql(sql(stmt.query_map([project], metadata))?.collect::<rusqlite::Result<Vec<_>>>())?;
    Ok(json!(versions))
}

struct Snapshot {
    version: Version,
    content: String,
    entries: Vec<Included>,
}

fn snapshot(conn: &Connection, project: &str, id: i64) -> Result<Snapshot> {
    let (version, content, entries): (Version, String, String) = sql(conn
        .query_row(
            &format!(
        "SELECT {META},b.content,v.entries FROM passport_version v JOIN passport_package_body b
         USING(project,digest) WHERE v.project=?1 AND v.id=?2"),
            params![project, id],
            |row| Ok((metadata(row)?, row.get(9)?, row.get(10)?)),
        )
        .optional())?
    .ok_or("passport_missing")?;
    if digest(content.as_bytes()) != version.hash {
        return Err("passport_storage");
    }
    Ok(Snapshot {
        version,
        content,
        entries: serde_json::from_str(&entries).map_err(|_| "passport_storage")?,
    })
}

fn restricted(conn: &Connection, project: &str) -> Result<BTreeSet<i64>> {
    let mut query = sql(conn.prepare(
        "SELECT id FROM passport_memory WHERE project=?1 AND (sensitivity<>'shareable' OR share=0)",
    ))?;
    let rows = sql(query.query_map([project], |row| row.get(0)))?;
    sql(rows.collect())
}

pub fn detail(conn: &Connection, project: &str, id: i64) -> Result<Value> {
    let snapshot = snapshot(conn, project, id)?;
    let restricted = restricted(conn, project)?;
    let redacted = snapshot
        .entries
        .iter()
        .any(|entry| restricted.contains(&entry.id))
        || super::has_secret(&snapshot.content);
    let entries: Vec<_> = snapshot
        .entries
        .iter()
        .filter(|entry| !restricted.contains(&entry.id))
        .collect();
    Ok(
        json!({"version":snapshot.version,"content":if redacted { "" } else { &snapshot.content },
        "entries":if redacted { Vec::new() } else { entries }, "redacted":redacted}),
    )
}

pub fn compare(
    conn: &Connection,
    project: &str,
    id: i64,
    spec: &Spec,
    hash: &str,
) -> Result<Value> {
    let new = build(conn, project, spec)?;
    if new.blocked {
        return Err("passport_secret");
    }
    if new.hash != hash {
        return Err("passport_changed");
    }
    differences(
        conn,
        project,
        &snapshot(conn, project, id)?,
        &new.content,
        &new.entries,
        new.tokens_approx,
    )
}

pub fn compare_versions(conn: &Connection, project: &str, id: i64, right: i64) -> Result<Value> {
    let old = snapshot(conn, project, id)?;
    let new = snapshot(conn, project, right)?;
    differences(
        conn,
        project,
        &old,
        &new.content,
        &new.entries,
        new.version.tokens_approx as usize,
    )
}

fn differences(
    conn: &Connection,
    project: &str,
    old: &Snapshot,
    new: &str,
    entries: &[Included],
    tokens: usize,
) -> Result<Value> {
    let restricted = restricted(conn, project)?;
    let left: BTreeMap<_, _> = old.entries.iter().map(|item| (item.id, item)).collect();
    let right: BTreeMap<_, _> = entries.iter().map(|item| (item.id, item)).collect();
    let ids: BTreeSet<_> = left.keys().chain(right.keys()).copied().collect();
    let mut changes = Vec::new();
    for id in ids {
        let before = left.get(&id);
        let after = right.get(&id);
        let redacted = restricted.contains(&id);
        let extract = |body: &str, item: Option<&&Included>| -> Result<String> {
            let Some(item) = item else {
                return Ok(String::new());
            };
            let part = body.get(item.start..item.end).ok_or("passport_storage")?;
            Ok(if redacted || super::has_secret(part) {
                String::new()
            } else {
                part.to_owned()
            })
        };
        let old_text = extract(&old.content, before)?;
        let new_text = extract(new, after)?;
        if before.is_some() && after.is_some() && old_text == new_text && !redacted {
            continue;
        }
        let info = after.or(before).ok_or("passport_storage")?;
        let kind = if redacted {
            "sensitivity"
        } else if before.is_none() {
            "added"
        } else if after.is_none() {
            "removed"
        } else {
            "changed"
        };
        changes.push(
            json!({"id":id,"kind":kind,"title":if redacted { "" } else { &info.title },
            "category":info.category,"before":old_text,"after":new_text}),
        );
    }
    let header = |text: &str, end: usize| -> Result<String> {
        let value = text.get(..end).ok_or("passport_storage")?;
        Ok(if super::has_secret(value) {
            String::new()
        } else {
            value.to_owned()
        })
    };
    let before = header(
        &old.content,
        old.entries
            .first()
            .map_or(old.content.len(), |item| item.start),
    )?;
    let after = header(new, entries.first().map_or(new.len(), |item| item.start))?;
    Ok(
        json!({"changes":changes,"header":if before!=after { Some([before,after]) } else { None },
        "bytes":new.len() as i64-old.version.bytes,"tokens":tokens as i64-old.version.tokens_approx}),
    )
}

pub fn remove(conn: &Connection, project: &str, id: i64) -> Result<()> {
    let rows = sql(conn.execute(
        "DELETE FROM passport_version WHERE project=?1 AND id=?2 AND NOT EXISTS(
        SELECT 1 FROM scheduler_context WHERE version=?2)",
        params![project, id],
    ))?;
    if rows == 0 {
        return Err("passport_version_unavailable");
    }
    collect(conn)
}

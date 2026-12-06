use super::{files, id, platform, Entry, Manifest, Progress, Result, Timeline, LIMIT};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeSet, HashSet},
    fs::File,
    io::{self, Seek},
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Operation {
    path: String,
    before: Option<Entry>,
    pub(super) after: Option<Entry>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub(super) id: String,
    pub(super) project_id: String,
    pub(super) checkpoint_id: String,
    pub(super) operations: Vec<Operation>,
    skipped: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Recovery {
    id: String,
    backup_id: String,
    attempted: usize,
    operations: Vec<Operation>,
}

pub fn preview(
    timeline: &Timeline,
    project_id: &str,
    checkpoint_id: &str,
    selected: Option<&[String]>,
    remove: bool,
) -> Result<Plan> {
    if !list(timeline.db(), project_id)?.is_empty() {
        return Err("recovery_pending".into());
    }
    let project = timeline.project(project_id)?;
    let root = Timeline::root(&project)?;
    let target = timeline.manifest(project_id, checkpoint_id)?;
    timeline.verify_manifest(&target)?;
    let current = files::scan(&root, &project.exclusions, |file| {
        files::hash(file, io::sink(), LIMIT)
    })?;
    let paths: BTreeSet<_> = target.keys().chain(current.keys()).collect();
    let chosen = selected.map(|items| items.iter().collect::<HashSet<_>>());
    if chosen.as_ref().is_some_and(|items| {
        items.is_empty() || items.len() > 50_000 || items.iter().any(|name| !paths.contains(*name))
    }) {
        return Err("invalid_selection".into());
    }
    let mut skipped = 0;
    let mut operations = Vec::new();
    for path in paths {
        if chosen.as_ref().is_some_and(|items| !items.contains(path)) {
            continue;
        }
        let before = current.get(path);
        let after = target.get(path);
        if before == after || (after.is_none() && !remove) {
            continue;
        }
        if !files::allowed(&root, &project.exclusions, path)? {
            skipped += 1;
            continue;
        }
        // Distinguish a missing name from a file excluded by policy or from a directory collision.
        if before.is_none() && files::live_entry(&root, path)?.is_some() {
            return Err("path_conflict".into());
        }
        operations.push(Operation {
            path: path.into(),
            before: before.cloned(),
            after: after.cloned(),
        });
    }
    Ok(Plan {
        id: id()?,
        project_id: project_id.into(),
        checkpoint_id: checkpoint_id.into(),
        operations,
        skipped,
    })
}

fn path_tag(root: &Path, id: &str, index: usize, undo: bool) -> PathBuf {
    let kind = if undo { "undo" } else { "old" };
    root.join(format!(".acc-tm-{kind}-{id}-{index}"))
}

fn known_file(path: &Path, entry: &Entry) -> Result<Option<File>> {
    match platform::regular(path, true) {
        Ok(file) => {
            files::verify(&file, entry)?;
            Ok(Some(file))
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

fn clear_parked(path: &Path, entry: &Entry) -> Result<()> {
    if let Some(file) = known_file(path, entry)? {
        platform::remove_open(&file)?;
    }
    Ok(())
}

struct Change<'a> {
    before: Option<&'a Entry>,
    after: Option<&'a Entry>,
    parked: &'a Path,
    expected_identity: Option<&'a str>,
}

fn change(
    timeline: &Timeline,
    root: &platform::Directory,
    path: &str,
    operation: Change<'_>,
    record: impl FnOnce(&str) -> Result<()>,
) -> Result<()> {
    let Change {
        before,
        after,
        parked,
        expected_identity,
    } = operation;
    let (_parent, target) = files::guarded_parent(root, path, after.is_some())?;
    let directory = target.parent().ok_or("unsafe_path")?;
    let mut staged = None;
    if let Some(entry) = after {
        files::copy_budget(directory, entry.size)?;
        let mut source = platform::regular(&timeline.object(&entry.hash)?, false)?;
        let mut temp = tempfile::Builder::new()
            .prefix(".acc-tm-stage-")
            .tempfile_in(directory)?;
        source.rewind()?;
        if files::hash(source, &mut temp, entry.size)? != *entry {
            return Err("integrity".into());
        }
        temp.as_file().sync_all()?;
        record(&platform::identity(temp.as_file())?)?;
        staged = Some(temp);
    }
    if let Some(before) = before {
        let file = known_file(&target, before)?.ok_or("file_changed")?;
        if let Some(expected) = expected_identity {
            if platform::identity(&file)? != expected {
                return Err("rollback_conflict".into());
            }
        }
        platform::move_open(&file, parked)?;
    } else {
        match std::fs::symlink_metadata(&target) {
            Ok(_) => return Err("file_changed".into()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
    }
    if let Some(staged) = staged {
        staged
            .persist_noclobber(&target)
            .map_err(|error| error.error)?;
    }
    Ok(())
}

pub fn apply(timeline: &mut Timeline, plan: Plan, progress: &impl Fn(Progress<'_>)) -> Result<()> {
    if plan.operations.is_empty() {
        return Ok(());
    }
    if !list(timeline.db(), &plan.project_id)?.is_empty() {
        return Err("recovery_pending".into());
    }
    let project = timeline.project(&plan.project_id)?;
    let root = Timeline::root(&project)?;
    let target = timeline.manifest(&plan.project_id, &plan.checkpoint_id)?;
    timeline.verify_manifest(&target)?;
    let backup = timeline.snapshot(&project, "", "", "before_restore", None, progress)?;
    let before = timeline.manifest(&plan.project_id, &backup)?;
    for op in &plan.operations {
        if before.get(&op.path) != op.before.as_ref()
            || target.get(&op.path) != op.after.as_ref()
            || !files::allowed(&root, &project.exclusions, &op.path)?
        {
            return Err("file_changed".into());
        }
    }
    timeline.db().execute("INSERT INTO recovery(id,project,backup,target,operations,status) VALUES(?1,?2,?3,?4,?5,'pending')",
        params![plan.id,plan.project_id,backup,plan.checkpoint_id,serde_json::to_string(&plan.operations)?])?;
    let outcome = (|| {
        for (index, op) in plan.operations.iter().enumerate() {
            timeline.db().execute(
                "UPDATE recovery SET cursor=?2 WHERE id=?1",
                params![plan.id, (index + 1) as i64],
            )?;
            let path = root.path.join(files::relative(&op.path)?);
            let park = path_tag(path.parent().ok_or("unsafe_path")?, &plan.id, index, false);
            change(
                timeline,
                &root,
                &op.path,
                Change {
                    before: op.before.as_ref(),
                    after: op.after.as_ref(),
                    parked: &park,
                    expected_identity: None,
                },
                |identity| {
                    timeline.db().execute(
                        "INSERT INTO recovery_written VALUES(?1,?2,?3)",
                        params![plan.id, index as i64, identity],
                    )?;
                    Ok(())
                },
            )?;
            if index % 20 == 0 {
                progress(Progress {
                    phase: "restore",
                    files: index + 1,
                    bytes: 0,
                });
            }
        }
        for (index, op) in plan.operations.iter().enumerate() {
            if let Some(before) = &op.before {
                let (_parent, path) = files::guarded_parent(&root, &op.path, false)?;
                clear_parked(
                    &path_tag(path.parent().ok_or("unsafe_path")?, &plan.id, index, false),
                    before,
                )?;
            }
        }
        timeline
            .db()
            .execute("DELETE FROM recovery WHERE id=?1", [&plan.id])?;
        Ok(())
    })();
    if outcome.is_err() {
        let _ = timeline.db().execute(
            "UPDATE recovery SET status='failed' WHERE id=?1",
            [&plan.id],
        );
        let _ = rollback(timeline, &plan.project_id, &plan.id);
    }
    outcome
}

pub fn list(db: &rusqlite::Connection, project: &str) -> Result<Vec<Recovery>> {
    let mut query =
        db.prepare("SELECT id,backup,cursor,operations FROM recovery WHERE project=?1")?;
    let mut rows = query.query([project])?;
    let mut result = Vec::new();
    while let Some(row) = rows.next()? {
        let data: String = row.get(3)?;
        result.push(Recovery {
            id: row.get(0)?,
            backup_id: row.get(1)?,
            attempted: row.get::<_, i64>(2)? as usize,
            operations: serde_json::from_str(&data)?,
        });
    }
    Ok(result)
}

fn validate(journal: &Recovery, before: &Manifest, after: &Manifest) -> Result<()> {
    let mut seen = HashSet::new();
    if journal.id.len() != 32
        || !journal.id.bytes().all(|c| c.is_ascii_hexdigit())
        || journal.operations.len() > 100_000
        || journal.attempted > journal.operations.len()
    {
        return Err("integrity".into());
    }
    for op in &journal.operations {
        files::relative(&op.path)?;
        if before.get(&op.path) != op.before.as_ref()
            || after.get(&op.path) != op.after.as_ref()
            || op.before == op.after
            || !seen.insert(op.path.to_lowercase())
        {
            return Err("integrity".into());
        }
    }
    Ok(())
}

pub fn rollback(timeline: &Timeline, project_id: &str, recovery_id: &str) -> Result<()> {
    let journal = list(timeline.db(), project_id)?
        .into_iter()
        .find(|row| row.id == recovery_id)
        .ok_or("not_found")?;
    let target: String = timeline.db().query_row(
        "SELECT target FROM recovery WHERE id=?1",
        [recovery_id],
        |row| row.get(0),
    )?;
    let project = timeline.project(project_id)?;
    let root = Timeline::root(&project)?;
    let backup = timeline.manifest(project_id, &journal.backup_id)?;
    let target = timeline.manifest(project_id, &target)?;
    validate(&journal, &backup, &target)?;
    timeline.verify_manifest(&backup)?;
    let mut conflict = None;
    for (index, op) in journal
        .operations
        .iter()
        .take(journal.attempted)
        .enumerate()
        .rev()
    {
        if let Err(error) =
            undo_operation(timeline, &root, &project.exclusions, recovery_id, index, op)
        {
            conflict.get_or_insert(error);
        }
    }
    if let Some(error) = conflict {
        return Err(error);
    }
    timeline
        .db()
        .execute("DELETE FROM recovery WHERE id=?1", [recovery_id])?;
    Ok(())
}

fn undo_operation(
    timeline: &Timeline,
    root: &platform::Directory,
    exclusions: &str,
    recovery: &str,
    index: usize,
    op: &Operation,
) -> Result<()> {
    let current = files::live_entry(root, &op.path)?;
    if !files::allowed(root, exclusions, &op.path)? {
        return Err("rollback_conflict".into());
    }
    let (_parent, path) = match files::guarded_parent(root, &op.path, false) {
        Ok(value) => value,
        Err(error) if error.missing() && current == op.before && current.is_none() => return Ok(()),
        Err(error) => return Err(error),
    };
    let parent = path.parent().ok_or("unsafe_path")?;
    let parked = path_tag(parent, recovery, index, false);
    let undo = path_tag(parent, recovery, index, true);
    if current != op.before {
        let interrupted = current.is_none()
            && (op
                .before
                .as_ref()
                .map(|before| known_file(&parked, before))
                .transpose()?
                .flatten()
                .is_some()
                || op
                    .after
                    .as_ref()
                    .map(|after| known_file(&undo, after))
                    .transpose()?
                    .flatten()
                    .is_some());
        let expected =
            if current.is_some() && current == op.after {
                Some(timeline.db().query_row(
                "SELECT identity FROM recovery_written WHERE journal=?1 AND operation=?2",
                params![recovery,index as i64], |row| row.get::<_, String>(0),
            ).optional()?.ok_or("rollback_conflict")?)
            } else {
                None
            };
        if expected.is_none() && !interrupted {
            return Err("rollback_conflict".into());
        }
        change(
            timeline,
            root,
            &op.path,
            Change {
                before: current.as_ref(),
                after: op.before.as_ref(),
                parked: &undo,
                expected_identity: expected.as_deref(),
            },
            |_| Ok(()),
        )?;
    }
    if let Some(before) = &op.before {
        clear_parked(&parked, before)?;
    }
    if let Some(after) = &op.after {
        clear_parked(&undo, after)?;
    }
    Ok(())
}

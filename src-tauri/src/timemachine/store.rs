use super::{
    diff, files, id, platform, restore, unix_ms, Activity, Checkpoint, Entry, Manifest, Progress,
    Project, Result, LIMIT,
};
use rusqlite::{params, Connection};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashSet, VecDeque},
    fs::{self, File, OpenOptions},
    io,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const MAX_SNAPSHOTS: u64 = 512;
const PROGRESS_PERIOD: Duration = Duration::from_millis(150);

pub struct Timeline {
    db: Connection,
    depot: PathBuf,
    _lock: File,
    plans: VecDeque<(Instant, restore::Plan)>,
}

impl Timeline {
    pub fn doctor_check(&self) -> crate::doctor::Check {
        use crate::doctor::{Category::Application, Check, Rule, Status};
        let mut check = Check::new(
            "timeline",
            Application,
            Rule::Timeline,
            Status::Unknown,
            "timeline",
        );
        if let Ok(projects) = self.projects() {
            let unavailable = projects.iter().filter(|project| !project.available).count();
            check.status = if unavailable > 0 {
                Status::Warning
            } else {
                Status::Healthy
            };
            check = check
                .number("projects", projects.len() as u64)
                .number("unavailableProjects", unavailable as u64);
        }
        if let Ok(bytes) = platform::free_space(&self.depot) {
            check = check.number("freeBytes", bytes);
        }
        if let Ok(count) = self
            .db
            .query_row("SELECT count(*) FROM recovery", [], |row| {
                row.get::<_, u32>(0)
            })
        {
            check = check.number("recoveries", u64::from(count));
            if count > 0 && check.status == Status::Healthy {
                check.status = Status::Warning;
            }
        }
        check
    }

    pub fn passport_checkpoint(&self, project: &str, checkpoint: &str) -> bool {
        self.db
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM checkpoints WHERE project=?1 AND id=?2)",
                params![project, checkpoint],
                |row| row.get(0),
            )
            .unwrap_or(false)
    }
    pub fn passport_project(&self, id: &str) -> bool {
        self.project(id).is_ok()
    }

    pub fn passport_document(
        &self,
        id: &str,
        path: &Path,
    ) -> crate::passport::Result<(String, String)> {
        self.read_passport_document(id, path, false)
    }

    fn read_passport_document(
        &self,
        id: &str,
        path: &Path,
        discover: bool,
    ) -> crate::passport::Result<(String, String)> {
        use std::io::Read;
        let project = self.project(id).map_err(|_| "passport_project")?;
        let root = Self::root(&project).map_err(|_| "passport_project")?;
        let parent = path.parent().ok_or("passport_file")?;
        let _parent = platform::Directory::open(parent).map_err(|_| "passport_file")?;
        let file = platform::regular(path, false).map_err(|_| "passport_file")?;
        let canonical = path.canonicalize().map_err(|_| "passport_file")?;
        let same = platform::regular(&canonical, false)
            .and_then(|current| Ok(platform::identity(&file)? == platform::identity(&current)?))
            .map_err(|_| "passport_file")?;
        if !same {
            return Err("passport_file");
        }
        let root_path = root.path.canonicalize().map_err(|_| "passport_project")?;
        let relative = canonical
            .strip_prefix(root_path)
            .map_err(|_| "passport_file")?;
        let source = relative.to_str().ok_or("passport_file")?.replace('\\', "/");
        let lower = source.to_ascii_lowercase();
        if lower.contains(':')
            || lower.split('/').any(|part| {
                part.starts_with(".env")
                    || part.starts_with("id_")
                    || [
                        ".git",
                        ".ssh",
                        ".gnupg",
                        ".aws",
                        "secrets",
                        "credentials",
                        "cookies",
                        "node_modules",
                    ]
                    .contains(&part)
                    || part.starts_with("secret")
                    || part.contains("password")
                    || part.contains("private_key")
            })
            || !matches!(
                path.extension()
                    .and_then(|ext| ext.to_str())
                    .map(str::to_ascii_lowercase)
                    .as_deref(),
                Some("md" | "markdown" | "txt" | "mdc")
            ) && lower.rsplit('/').next() != Some(".cursorrules")
                && !(discover && matches!(lower.as_str(), "package.json" | "cargo.toml"))
        {
            return Err("passport_file");
        }
        if discover
            && (!crate::passport::smart::allowed(&source)
                || !files::allowed(&root, &project.exclusions, &source)
                    .map_err(|_| "passport_file")?)
        {
            return Err("passport_file");
        }
        let mut bytes = Vec::new();
        file.take(crate::passport::MAX_DOCUMENT as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| "passport_file")?;
        if bytes.len() > crate::passport::MAX_DOCUMENT || bytes.contains(&0) {
            return Err("passport_file");
        }
        let text = String::from_utf8(bytes).map_err(|_| "passport_file")?;
        Ok((source, text.trim_start_matches('\u{feff}').to_owned()))
    }

    pub fn passport_source(
        &self,
        id: &str,
        relative: &str,
    ) -> crate::passport::Result<(String, String)> {
        if !crate::passport::smart::allowed(relative) {
            return Err("passport_file");
        }
        let project = self.project(id).map_err(|_| "passport_project")?;
        let root = Self::root(&project).map_err(|_| "passport_project")?;
        if fs::symlink_metadata(root.path.join(relative))
            .is_err_and(|error| error.kind() == io::ErrorKind::NotFound)
        {
            return Err("passport_source_missing");
        }
        let (_, path) =
            files::guarded_parent(&root, relative, false).map_err(|_| "passport_file")?;
        self.read_passport_document(id, &path, true)
    }

    pub fn passport_sources(&self, id: &str) -> crate::passport::Result<Vec<String>> {
        let project = self.project(id).map_err(|_| "passport_project")?;
        let root = Self::root(&project).map_err(|_| "passport_project")?;
        let mut names = crate::passport::smart::ROOT_FILES
            .iter()
            .map(|name| (*name).to_owned())
            .collect::<Vec<_>>();
        if files::allowed_directory(&root, &project.exclusions, "docs").unwrap_or(false) {
            let mut queue = VecDeque::from([("docs".to_owned(), 0)]);
            while let Some((folder, depth)) = queue.pop_front() {
                let path = root.path.join(&folder);
                let Ok(_directory) = platform::Directory::open(&path) else {
                    continue;
                };
                let Ok(entries) = fs::read_dir(path) else {
                    continue;
                };
                for entry in entries.take(64).flatten() {
                    if names.len() >= 32 {
                        break;
                    }
                    let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
                        continue;
                    };
                    if name.starts_with('.') {
                        continue;
                    }
                    let relative = format!("{folder}/{name}");
                    let Ok(kind) = entry.file_type() else {
                        continue;
                    };
                    if kind.is_dir()
                        && depth == 0
                        && queue.len() < 8
                        && crate::passport::smart::allowed(&format!("{relative}/index.md"))
                        && files::allowed_directory(&root, &project.exclusions, &relative)
                            .unwrap_or(false)
                    {
                        queue.push_back((relative, 1));
                    } else if kind.is_file() && crate::passport::smart::allowed(&relative) {
                        names.push(relative);
                    }
                }
            }
        }
        names.retain(|name| files::allowed(&root, &project.exclusions, name).unwrap_or(false));
        names.sort();
        Ok(names)
    }

    pub fn passport_export(
        directory: &Path,
        file: &str,
        content: &str,
    ) -> crate::passport::Result<()> {
        use std::io::Write;
        let _directory = platform::Directory::open(directory).map_err(|_| "passport_file")?;
        let path = directory.join(file);
        let mut output = tempfile::NamedTempFile::new_in(directory).map_err(|_| "passport_file")?;
        output
            .write_all(content.as_bytes())
            .and_then(|_| output.as_file().sync_all())
            .map_err(|_| "passport_file")?;
        output.persist_noclobber(path).map_err(|error| {
            if error.error.kind() == io::ErrorKind::AlreadyExists {
                "passport_file_exists"
            } else {
                "passport_file"
            }
        })?;
        Ok(())
    }

    pub fn open(path: &Path) -> Result<Self> {
        fs::create_dir_all(path)?;
        let path = path.canonicalize()?;
        let _dir = platform::Directory::open(&path)?;
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(path.join("writer.lock"))?;
        lock.try_lock().map_err(|_| "storage_in_use")?;
        let depot = path.join("objects");
        fs::create_dir_all(&depot)?;
        let _objects = platform::Directory::open(&depot)?;
        let mut db = Connection::open(path.join("timeline.sqlite3"))?;
        db.execute_batch("PRAGMA foreign_keys=ON; PRAGMA synchronous=FULL;")?;
        let schema = db.transaction()?;
        let version: u32 = schema.pragma_query_value(None, "user_version", |row| row.get(0))?;
        match version {
            0 => {
                schema.execute_batch(
                    "CREATE TABLE projects(id TEXT PRIMARY KEY, name TEXT NOT NULL, root TEXT NOT NULL UNIQUE,
                       identity TEXT NOT NULL, added INTEGER NOT NULL, exclusions TEXT NOT NULL,
                       automatic INTEGER NOT NULL DEFAULT 0, auto_since INTEGER NOT NULL DEFAULT 0, last_auto INTEGER NOT NULL DEFAULT 0) STRICT;
                     CREATE TABLE checkpoints(id TEXT PRIMARY KEY, project TEXT NOT NULL REFERENCES projects(id),
                       created INTEGER NOT NULL, name TEXT NOT NULL, description TEXT NOT NULL, kind TEXT NOT NULL,
                       git TEXT, session TEXT, digest TEXT NOT NULL) STRICT;
                     CREATE INDEX checkpoint_project ON checkpoints(project,created DESC);
                     CREATE TABLE files(checkpoint TEXT NOT NULL REFERENCES checkpoints(id) ON DELETE CASCADE,
                       path TEXT NOT NULL, hash TEXT NOT NULL, size INTEGER NOT NULL, PRIMARY KEY(checkpoint,path)) STRICT;
                     CREATE INDEX file_objects ON files(hash);
                     CREATE TABLE observations(project TEXT NOT NULL REFERENCES projects(id),
                       observed INTEGER NOT NULL, event TEXT NOT NULL, PRIMARY KEY(project,event)) STRICT;
                     CREATE TABLE recovery(id TEXT PRIMARY KEY, project TEXT NOT NULL REFERENCES projects(id),
                       backup TEXT NOT NULL REFERENCES checkpoints(id), target TEXT NOT NULL REFERENCES checkpoints(id), operations TEXT NOT NULL,
                       cursor INTEGER NOT NULL DEFAULT 0, status TEXT NOT NULL) STRICT;
                     PRAGMA user_version=1;",
                )?;
            }
            1 | 2 => {}
            _ => return Err("unsupported_schema".into()),
        }
        if version < 2 {
            schema.execute_batch(
                "CREATE TABLE recovery_written (
                    journal TEXT NOT NULL REFERENCES recovery(id) ON DELETE CASCADE,
                    operation INTEGER NOT NULL, identity TEXT NOT NULL,
                    PRIMARY KEY(journal, operation)
                 ) STRICT;
                 PRAGMA user_version=2;",
            )?;
        }
        schema.commit()?;
        let timeline = Self {
            db,
            depot,
            _lock: lock,
            plans: VecDeque::new(),
        };
        timeline.cleanup()?;
        Ok(timeline)
    }

    fn decode_project(row: &rusqlite::Row<'_>) -> rusqlite::Result<Project> {
        let path = PathBuf::from(row.get::<_, String>(2)?);
        let identity: String = row.get(3)?;
        let available = platform::Directory::open(&path)
            .and_then(|dir| dir.id())
            .is_ok_and(|id| id == identity);
        Ok(Project {
            id: row.get(0)?,
            name: row.get(1)?,
            path,
            identity,
            added_at: row.get::<_, i64>(4)? as u64,
            exclusions: row.get(5)?,
            automatic: row.get(6)?,
            checkpoints: row.get::<_, i64>(7)? as u64,
            unique_bytes: row.get::<_, i64>(8)? as u64,
            available,
        })
    }

    const PROJECTS: &'static str =
        "SELECT id,name,root,identity,added,exclusions,automatic,
         (SELECT count(*) FROM checkpoints c WHERE c.project=p.id),
         (SELECT coalesce(sum(x.size),0) FROM (SELECT f.hash,max(f.size) size FROM files f JOIN checkpoints c ON c.id=f.checkpoint WHERE c.project=p.id GROUP BY f.hash) x)
         FROM projects p";

    pub fn projects(&self) -> Result<Vec<Project>> {
        let mut query = self
            .db
            .prepare(&format!("{} ORDER BY added,id", Self::PROJECTS))?;
        let projects = query.query_map([], Self::decode_project)?;
        Ok(projects.collect::<rusqlite::Result<_>>()?)
    }

    pub(super) fn project(&self, id: &str) -> Result<Project> {
        Ok(self.db.query_row(
            &format!("{} WHERE p.id=?1", Self::PROJECTS),
            [id],
            Self::decode_project,
        )?)
    }

    pub fn add(&self, path: &Path) -> Result<Project> {
        if !path.is_absolute()
            || !platform::fixed_local(path)
            || path
                .components()
                .any(|part| matches!(part, std::path::Component::ParentDir))
        {
            return Err("unsafe_root".into());
        }
        let original = platform::Directory::open(path)?;
        let root = path.canonicalize()?;
        if root.parent().is_none() || root.components().count() < 3 {
            return Err("unsafe_root".into());
        }
        let root_key = path_key(&root);
        let protected = [
            "USERPROFILE",
            "SystemRoot",
            "ProgramFiles",
            "ProgramFiles(x86)",
            "ProgramData",
            "LOCALAPPDATA",
            "APPDATA",
            "PUBLIC",
        ]
        .into_iter()
        .filter_map(std::env::var_os)
        .filter_map(|path| PathBuf::from(path).canonicalize().ok());
        for path in protected {
            let key = path_key(&path);
            if contains(&root_key, &key)
                || (path
                    != std::env::var_os("USERPROFILE")
                        .and_then(|home| PathBuf::from(home).canonicalize().ok())
                        .unwrap_or_default()
                    && contains(&key, &root_key))
            {
                return Err("unsafe_root".into());
            }
        }
        let storage = path_key(self.depot.parent().ok_or("unsafe_root")?);
        if contains(&root_key, &storage) || contains(&storage, &root_key) {
            return Err("unsafe_root".into());
        }
        if self.projects()?.iter().any(|entry| {
            let key = path_key(&entry.path);
            contains(&key, &root_key) || contains(&root_key, &key)
        }) {
            return Err("overlapping_project".into());
        }
        let name = root
            .file_name()
            .and_then(|value| value.to_str())
            .ok_or("unsafe_root")?;
        let project_id = id()?;
        self.db.execute("INSERT INTO projects(id,name,root,identity,added,exclusions) VALUES(?1,?2,?3,?4,?5,'')",
            params![project_id, name, root.to_str().ok_or("unsafe_root")?, original.id()?, unix_ms()])?;
        self.project(&project_id)
    }

    pub fn settings(&mut self, project_id: &str, exclusions: &str, automatic: bool) -> Result<()> {
        let project = self.project(project_id)?;
        files::rules(&project.path, exclusions)?;
        self.db.execute("UPDATE projects SET exclusions=?2, automatic=?3, auto_since=CASE WHEN automatic<>?3 THEN ?4 ELSE auto_since END WHERE id=?1",
            params![project_id, exclusions, automatic, unix_ms()])?;
        self.plans.retain(|(_, plan)| plan.project_id != project_id);
        Ok(())
    }

    pub(super) fn root(project: &Project) -> Result<platform::Directory> {
        let root = platform::Directory::open(&project.path)?;
        if root.id()? != project.identity {
            return Err("root_changed".into());
        }
        Ok(root)
    }

    pub fn history(&self, project: &str) -> Result<Vec<Checkpoint>> {
        self.project(project)?;
        let mut query = self.db.prepare(
            "SELECT c.id,c.project,c.created,c.name,c.description,c.kind,c.git,c.session,count(f.path),coalesce(sum(f.size),0)
             FROM checkpoints c LEFT JOIN files f ON f.checkpoint=c.id WHERE c.project=?1 GROUP BY c.id ORDER BY c.created DESC,c.rowid DESC")?;
        let records = query.query_map([project], |row| {
            Ok(Checkpoint {
                id: row.get(0)?,
                project_id: row.get(1)?,
                created_at: row.get::<_, i64>(2)? as u64,
                name: row.get(3)?,
                description: row.get(4)?,
                kind: row.get(5)?,
                git_commit: row.get(6)?,
                session: row.get(7)?,
                file_count: row.get::<_, i64>(8)? as u64,
                bytes: row.get::<_, i64>(9)? as u64,
            })
        })?;
        Ok(records.collect::<rusqlite::Result<_>>()?)
    }

    pub fn capture(
        &mut self,
        project: &str,
        name: &str,
        description: &str,
        progress: &impl Fn(Progress<'_>),
    ) -> Result<String> {
        if name.trim().is_empty() || name.len() > 256 || description.len() > 4096 {
            return Err("invalid_label".into());
        }
        let project = self.project(project)?;
        self.snapshot(&project, name.trim(), description, "manual", None, progress)
    }

    pub fn scheduler_workspace(
        &mut self,
        project: &str,
        job: i64,
        checkpoint: bool,
        progress: &impl Fn(Progress<'_>),
    ) -> Result<crate::scheduler::Workspace> {
        let project = self.project(project)?;
        let root = Self::root(&project)?;
        let checkpoint = checkpoint
            .then(|| {
                self.snapshot(
                    &project,
                    &format!("Scheduler #{}", job),
                    "",
                    "scheduler",
                    None,
                    progress,
                )
            })
            .transpose()?;
        Ok(crate::scheduler::Workspace {
            path: root.path.clone(),
            lease: Box::new(root),
            checkpoint,
            compare: None,
        })
    }

    pub fn observe(&mut self, event: Activity, progress: &impl Fn(Progress<'_>)) -> Result<bool> {
        let Ok(path) = event.cwd.canonicalize() else {
            return Ok(false);
        };
        let key = path_key(&path);
        let project_id = {
            let mut query = self
                .db
                .prepare("SELECT id,root FROM projects WHERE automatic=1")?;
            let roots = query.query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })?;
            let mut matched = None;
            for record in roots {
                let (id, root) = record?;
                if contains(&path_key(Path::new(&root)), &key) {
                    matched = Some(id);
                    break;
                }
            }
            matched
        };
        let Some(project_id) = project_id else {
            return Ok(false);
        };
        let project = self.project(&project_id)?;
        let (since, last): (i64, i64) = self.db.query_row(
            "SELECT auto_since,last_auto FROM projects WHERE id=?1",
            [&project.id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        let now = unix_ms();
        let Ok(at) = i64::try_from(event.at) else {
            return Ok(false);
        };
        if at <= since || at < now - 60_000 || at > now + 5_000 {
            return Ok(false);
        }
        let marker = super::hex(&Sha256::digest(serde_json::to_vec(&(
            &event.session,
            &event.turn,
            event.finished,
        ))?));
        let tx = self.db.transaction()?;
        let inserted = tx.execute(
            "INSERT OR IGNORE INTO observations VALUES(?1,?2,?3)",
            params![project.id, now, marker],
        )?;
        let capture = inserted != 0 && now.saturating_sub(last) >= 60_000;
        if capture {
            tx.execute(
                "UPDATE projects SET last_auto=?2 WHERE id=?1",
                params![project.id, now],
            )?;
        }
        tx.execute(
            "DELETE FROM observations WHERE observed < ?1",
            [now - 86_400_000],
        )?;
        tx.commit()?;
        if capture {
            let kind = if event.finished {
                "after_task"
            } else {
                "observed_activity"
            };
            self.snapshot(&project, "", "", kind, Some(&event.session), progress)?;
        }
        Ok(capture)
    }

    pub(super) fn snapshot(
        &mut self,
        project: &Project,
        name: &str,
        description: &str,
        kind: &str,
        session: Option<&str>,
        progress: &impl Fn(Progress<'_>),
    ) -> Result<String> {
        let result = self.write_snapshot(project, name, description, kind, session, progress);
        if result.is_err() {
            let _ = self.cleanup();
        }
        result
    }

    fn write_snapshot(
        &mut self,
        project: &Project,
        name: &str,
        description: &str,
        kind: &str,
        session: Option<&str>,
        progress: &impl Fn(Progress<'_>),
    ) -> Result<String> {
        let root = Self::root(project)?;
        let _depot = platform::Directory::open(&self.depot)?;
        let count: i64 = self
            .db
            .query_row("SELECT count(*) FROM checkpoints", [], |row| row.get(0))?;
        if count as u64 >= MAX_SNAPSHOTS {
            return Err("checkpoint_limit".into());
        }
        let mut stored = self.db.query_row(
            "SELECT coalesce(sum(size),0) FROM (SELECT max(size) size FROM files GROUP BY hash)",
            [],
            |row| row.get::<_, i64>(0),
        )? as u64;
        let mut count = 0;
        let mut bytes = 0u64;
        let mut last = Instant::now();
        progress(Progress {
            phase: kind,
            files: 0,
            bytes: 0,
        });
        let manifest = files::scan(&root, &project.exclusions, |file| {
            let size = file.metadata()?.len();
            let entry = files::hash(file, io::sink(), LIMIT)?;
            let destination = self.object(&entry.hash)?;
            if destination.exists() {
                files::verify(&platform::regular(&destination, false)?, &entry)?;
            } else {
                if size > LIMIT.saturating_sub(stored) {
                    return Err("storage_limit".into());
                }
                files::copy_budget(&self.depot, size)?;
                let mut temp = tempfile::Builder::new()
                    .prefix(".acc-tm-")
                    .tempfile_in(&self.depot)?;
                use std::io::Seek;
                let mut source = file;
                source.rewind()?;
                if files::hash(&mut source, &mut temp, size)? != entry {
                    return Err("file_changed".into());
                }
                temp.as_file().sync_all()?;
                temp.persist_noclobber(destination)
                    .map_err(|error| error.error)?;
                stored += size;
            }
            count += 1;
            bytes = bytes.saturating_add(size);
            if last.elapsed() >= PROGRESS_PERIOD {
                progress(Progress {
                    phase: kind,
                    files: count,
                    bytes,
                });
                last = Instant::now();
            }
            Ok(entry)
        })?;
        let existing: i64 = self
            .db
            .query_row("SELECT count(*) FROM files", [], |row| row.get(0))?;
        if existing + count as i64 > 500_000 {
            return Err("checkpoint_limit".into());
        }
        let snapshot = id()?;
        let digest = manifest_hash(&manifest)?;
        let git = git_head(&root.path);
        let tx = self.db.transaction()?;
        tx.execute(
            "INSERT INTO checkpoints VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
            params![
                snapshot,
                project.id,
                unix_ms(),
                name,
                description,
                kind,
                git,
                session,
                digest
            ],
        )?;
        {
            let mut statement = tx.prepare("INSERT INTO files VALUES(?1,?2,?3,?4)")?;
            for (name, entry) in manifest {
                statement.execute(params![snapshot, name, entry.hash, entry.size as i64])?;
            }
        }
        tx.commit()?;
        progress(Progress {
            phase: kind,
            files: count,
            bytes,
        });
        Ok(snapshot)
    }

    pub(super) fn manifest(&self, project: &str, checkpoint: &str) -> Result<Manifest> {
        let digest: String = self.db.query_row(
            "SELECT digest FROM checkpoints WHERE id=?1 AND project=?2",
            params![checkpoint, project],
            |row| row.get(0),
        )?;
        let mut query = self
            .db
            .prepare("SELECT path,hash,size FROM files WHERE checkpoint=?1 ORDER BY path")?;
        let mut rows = query.query([checkpoint])?;
        let mut result = Manifest::new();
        let mut names = HashSet::new();
        while let Some(row) = rows.next()? {
            let name: String = row.get(0)?;
            files::relative(&name)?;
            let hash: String = row.get(1)?;
            let size: i64 = row.get(2)?;
            if !valid_hash(&hash)
                || size < 0
                || size as u64 > LIMIT
                || !names.insert(name.to_lowercase())
                || result.len() >= 50_000
            {
                return Err("integrity".into());
            }
            result.insert(
                name,
                Entry {
                    hash,
                    size: size as u64,
                },
            );
        }
        if names.iter().any(|name| {
            name.match_indices('/')
                .any(|(at, _)| names.contains(&name[..at]))
        }) || manifest_hash(&result)? != digest
        {
            return Err("integrity".into());
        }
        Ok(result)
    }

    pub(super) fn object(&self, hash: &str) -> Result<PathBuf> {
        if !valid_hash(hash) {
            return Err("integrity".into());
        }
        Ok(self.depot.join(hash))
    }

    pub(super) fn verify_manifest(&self, manifest: &Manifest) -> Result<()> {
        let mut verified = HashSet::new();
        for entry in manifest.values() {
            if verified.insert((&entry.hash, entry.size)) {
                files::verify(
                    &platform::regular(&self.object(&entry.hash)?, false)?,
                    entry,
                )?;
            }
        }
        Ok(())
    }

    pub fn compare(
        &self,
        project: &str,
        left: &str,
        right: Option<&str>,
    ) -> Result<diff::Comparison> {
        let before = self.manifest(project, left)?;
        let after = match right {
            Some(id) => self.manifest(project, id)?,
            None => {
                let project = self.project(project)?;
                files::scan(&Self::root(&project)?, &project.exclusions, |file| {
                    files::hash(file, io::sink(), LIMIT)
                })?
            }
        };
        Ok(diff::compare(before, after))
    }

    pub fn text(
        &self,
        project: &str,
        left: &str,
        right: Option<&str>,
        path: &str,
    ) -> Result<diff::TextDiff> {
        diff::text(self, project, left, right, path)
    }

    pub fn delete(&mut self, project: &str, checkpoint: &str) -> Result<()> {
        if self.db.execute(
            "DELETE FROM checkpoints WHERE project=?1 AND id=?2 AND
            NOT EXISTS (SELECT 1 FROM recovery WHERE backup=?2 OR target=?2)",
            params![project, checkpoint],
        )? == 0
        {
            return Err("checkpoint_in_use".into());
        }
        self.plans
            .retain(|(_, plan)| plan.checkpoint_id != checkpoint);
        self.cleanup()?;
        Ok(())
    }

    pub fn prepare(
        &mut self,
        project: &str,
        checkpoint: &str,
        selected: Option<&[String]>,
        remove: bool,
    ) -> Result<restore::Plan> {
        let plan = restore::preview(self, project, checkpoint, selected, remove)?;
        self.plans
            .retain(|(at, _)| at.elapsed() < Duration::from_secs(300));
        if self.plans.len() >= 4 {
            self.plans.pop_front();
        }
        self.plans.push_back((Instant::now(), plan.clone()));
        Ok(plan)
    }

    pub fn restore(
        &mut self,
        token: &str,
        confirm: bool,
        remove_confirmed: bool,
        progress: &impl Fn(Progress<'_>),
    ) -> Result<()> {
        if !confirm {
            return Err("confirmation_required".into());
        }
        let index = self
            .plans
            .iter()
            .position(|(at, plan)| plan.id == token && at.elapsed() < Duration::from_secs(300))
            .ok_or("preview_expired")?;
        if self.plans[index]
            .1
            .operations
            .iter()
            .any(|op| op.after.is_none())
            && !remove_confirmed
        {
            return Err("confirmation_required".into());
        }
        let (_, plan) = self.plans.remove(index).ok_or("preview_expired")?;
        restore::apply(self, plan, progress)
    }

    pub fn recoveries(&self, project: &str) -> Result<Vec<restore::Recovery>> {
        restore::list(&self.db, project)
    }
    pub fn rollback(&mut self, project: &str, recovery: &str, confirm: bool) -> Result<()> {
        if !confirm {
            return Err("confirmation_required".into());
        }
        restore::rollback(self, project, recovery)
    }

    pub(super) fn db(&self) -> &Connection {
        &self.db
    }

    fn cleanup(&self) -> Result<()> {
        let _guard = platform::Directory::open(&self.depot)?;
        let mut query = self.db.prepare("SELECT DISTINCT hash FROM files")?;
        let live = query
            .query_map([], |row| row.get::<_, String>(0))?
            .collect::<rusqlite::Result<HashSet<_>>>()?;
        for item in fs::read_dir(&self.depot)? {
            let item = item?;
            let Some(name) = item.file_name().into_string().ok() else {
                continue;
            };
            let metadata = fs::symlink_metadata(item.path())?;
            if !platform::ignored_entry(&metadata)
                && metadata.is_file()
                && ((valid_hash(&name) && !live.contains(&name)) || name.starts_with(".acc-tm-"))
            {
                fs::remove_file(item.path())?;
            }
        }
        Ok(())
    }
}

fn path_key(path: &Path) -> String {
    let path = path.to_string_lossy().replace('\\', "/").to_lowercase();
    path.trim_start_matches("//?/")
        .trim_end_matches('/')
        .to_owned()
}

fn contains(parent: &str, child: &str) -> bool {
    child == parent
        || child
            .strip_prefix(parent)
            .is_some_and(|suffix| suffix.starts_with('/'))
}

fn valid_hash(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}

fn manifest_hash(manifest: &Manifest) -> Result<String> {
    Ok(super::hex(&Sha256::digest(serde_json::to_vec(manifest)?)))
}

fn git_head(root: &Path) -> Option<String> {
    // Read only. The project is supplied as -C, never as the process working directory.
    let mut command = std::process::Command::new("git");
    command
        .args(["--no-optional-locks", "-C"])
        .arg(root)
        .args(["rev-parse", "--verify", "HEAD"])
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    let output = command.output().ok()?;
    let hash = std::str::from_utf8(&output.stdout).ok()?.trim();
    (output.status.success()
        && [40, 64].contains(&hash.len())
        && hash.bytes().all(|c| c.is_ascii_hexdigit()))
    .then(|| hash.to_owned())
}

#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn smart_passport_discovery_obeys_file_bounds_and_project_ignores() {
        let (_temp, root, timeline, project) = fixture();
        fs::create_dir(root.join("docs")).unwrap();
        fs::write(root.join("README.md"), "# Fixture").unwrap();
        fs::write(root.join("package.json"), r#"{"name":"fixture"}"#).unwrap();
        fs::write(root.join(".gitignore"), "docs/ignored.md\n").unwrap();
        fs::write(root.join("docs/ignored.md"), "ignored").unwrap();
        fs::write(
            root.join("docs/architecture.md"),
            "bounded project documentation",
        )
        .unwrap();
        fs::write(root.join("docs/large.md"), "a".repeat(64_001)).unwrap();
        let names = timeline.passport_sources(&project).unwrap();
        assert!(names.contains(&"docs/architecture.md".to_owned()));
        assert!(!names.contains(&"docs/ignored.md".to_owned()));
        assert!(timeline.passport_source(&project, "package.json").is_ok());
        assert_eq!(
            timeline.passport_source(&project, "docs/large.md"),
            Err("passport_file")
        );
        assert_eq!(
            timeline.passport_source(&project, "docs/ignored.md"),
            Err("passport_file")
        );
        assert_eq!(
            timeline.passport_source(&project, "docs/../README.md"),
            Err("passport_file")
        );
    }
    #[test]
    fn passport_checkpoint_membership_rejects_cross_project_and_deleted_links() {
        let (_temp, root, mut timeline, project) = fixture();
        std::fs::write(root.join("fixture.txt"), "content").unwrap();
        let id = timeline
            .capture(&project, "A snapshot", "QA", &|_| {})
            .unwrap();
        assert!(timeline.passport_checkpoint(&project, &id));
        assert!(!timeline.passport_checkpoint("other", &id));
        timeline.delete(&project, &id).unwrap();
        assert!(!timeline.passport_checkpoint(&project, &id));
    }
    #[test]
    fn passport_import_rejects_outside_files_links_and_sensitive_names_and_export_refuses_overwrite(
    ) {
        let (temp, root, timeline, project) = fixture();
        let doc = root.join("AGENTS.md");
        let secret = root.join(".env.md");
        let outside = temp.path().join("outside.md");
        std::fs::write(&doc, "# Reviewed text").unwrap();
        std::fs::write(&secret, "blocked by name").unwrap();
        std::fs::write(&outside, "outside").unwrap();
        let imported = timeline.passport_document(&project, &doc).unwrap();
        assert_eq!(imported, ("AGENTS.md".into(), "# Reviewed text".into()));
        assert_eq!(
            timeline.passport_document(&project, &secret),
            Err("passport_file")
        );
        assert_eq!(
            timeline.passport_document(&project, &outside),
            Err("passport_file")
        );
        let alias = root.join("alias.md");
        std::fs::hard_link(&outside, &alias).unwrap();
        assert_eq!(
            timeline.passport_document(&project, &alias),
            Err("passport_file")
        );
        assert_eq!(
            Timeline::passport_export(&root, "AGENTS.md", "replacement"),
            Err("passport_file_exists")
        );
        assert_eq!(std::fs::read_to_string(doc).unwrap(), "# Reviewed text");
    }

    use super::*;

    #[test]
    fn migrates_existing_timeline_and_preserves_its_snapshots() {
        let (site, root, mut store, project) = fixture();
        fs::write(root.join("source"), "working tree").unwrap();
        let checkpoint = store.capture(&project, "Legacy", "", &|_| {}).unwrap();
        store
            .db()
            .execute_batch("DROP TABLE recovery_written; PRAGMA user_version=1;")
            .unwrap();
        drop(store);
        let upgraded = Timeline::open(&site.path().join("store")).unwrap();
        assert_eq!(upgraded.history(&project).unwrap()[0].id, checkpoint);
        upgraded
            .verify_manifest(&upgraded.manifest(&project, &checkpoint).unwrap())
            .unwrap();
        let version: u32 = upgraded
            .db()
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version, 2);
    }

    #[test]
    fn rollback_preserves_identical_external_file_after_publication_race() {
        let (_site, root, mut store, project) = fixture();
        let file = root.join("new.txt");
        fs::write(&file, "checkpoint contents").unwrap();
        let target = store.capture(&project, "Target", "", &|_| {}).unwrap();
        fs::remove_file(&file).unwrap();
        let backup = store.capture(&project, "Backup", "", &|_| {}).unwrap();
        let plan = store.prepare(&project, &target, None, false).unwrap();
        store
            .db()
            .execute(
                "INSERT INTO recovery VALUES(?1,?2,?3,?4,?5,1,'pending')",
                params![
                    plan.id,
                    project,
                    backup,
                    target,
                    serde_json::to_string(&plan.operations).unwrap()
                ],
            )
            .unwrap();
        let intended = tempfile::NamedTempFile::new_in(&root).unwrap();
        let own_identity = platform::identity(intended.as_file()).unwrap();
        store
            .db()
            .execute(
                "INSERT INTO recovery_written VALUES(?1,0,?2)",
                params![plan.id, own_identity],
            )
            .unwrap();
        fs::write(&file, "checkpoint contents").unwrap();
        assert_eq!(
            store.rollback(&project, &plan.id, true).unwrap_err().code(),
            "rollback_conflict"
        );
        assert_eq!(fs::read_to_string(&file).unwrap(), "checkpoint contents");
        assert_eq!(store.recoveries(&project).unwrap().len(), 1);
    }

    #[test]
    fn rollback_verifies_the_identity_of_a_file_created_by_restore() {
        let (_site, root, mut store, project) = fixture();
        let file = root.join("new.txt");
        fs::write(&file, "checkpoint contents").unwrap();
        let target = store.capture(&project, "Target", "", &|_| {}).unwrap();
        fs::remove_file(&file).unwrap();
        let backup = store.capture(&project, "Backup", "", &|_| {}).unwrap();
        let plan = store.prepare(&project, &target, None, false).unwrap();
        store
            .db()
            .execute(
                "INSERT INTO recovery VALUES(?1,?2,?3,?4,?5,1,'pending')",
                params![
                    plan.id,
                    project,
                    backup,
                    target,
                    serde_json::to_string(&plan.operations).unwrap()
                ],
            )
            .unwrap();
        let mut intended = tempfile::NamedTempFile::new_in(&root).unwrap();
        use std::io::Write;
        intended.write_all(b"checkpoint contents").unwrap();
        let own_identity = platform::identity(intended.as_file()).unwrap();
        store
            .db()
            .execute(
                "INSERT INTO recovery_written VALUES(?1,0,?2)",
                params![plan.id, own_identity],
            )
            .unwrap();
        drop(intended.persist_noclobber(&file).unwrap());
        store.rollback(&project, &plan.id, true).unwrap();
        assert!(!file.exists());
        assert!(store.recoveries(&project).unwrap().is_empty());
    }

    fn fixture() -> (tempfile::TempDir, PathBuf, Timeline, String) {
        let audit = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .join(".audit");
        fs::create_dir_all(&audit).unwrap();
        let site = tempfile::Builder::new()
            .prefix("timeline-test-")
            .tempdir_in(audit)
            .unwrap();
        let project = site.path().join("project");
        fs::create_dir(&project).unwrap();
        let store = Timeline::open(&site.path().join("store")).unwrap();
        let id = store.add(&project).unwrap().id;
        (site, project, store, id)
    }

    #[test]
    fn snapshot_keeps_dirty_data_excludes_rules_and_deduplicates() {
        let (site, root, mut store, project) = fixture();
        fs::write(root.join(".gitignore"), "private.txt\n").unwrap();
        fs::write(root.join("private.txt"), "never").unwrap();
        fs::write(root.join(".env.local"), "never").unwrap();
        fs::write(root.join(".claude.json"), "never").unwrap();
        fs::write(root.join(".codex.json"), "never").unwrap();
        fs::write(root.join("oauth_creds.json"), "never").unwrap();
        fs::create_dir(root.join("nested")).unwrap();
        fs::write(root.join("nested/.gitignore"), "*.scratch\n").unwrap();
        fs::write(root.join("nested/example.scratch"), "never").unwrap();
        fs::write(root.join("loose.bin"), [0, 1, 2, 255]).unwrap();
        fs::write(root.join("duplicate.bin"), [0, 1, 2, 255]).unwrap();
        store.settings(&project, "duplicate.bin\n", false).unwrap();
        let first = store.capture(&project, "One", "", &|_| {}).unwrap();
        let second = store.capture(&project, "Two", "", &|_| {}).unwrap();
        let files = store.manifest(&project, &first).unwrap();
        assert_eq!(
            files.keys().map(String::as_str).collect::<Vec<_>>(),
            [".gitignore", "loose.bin", "nested/.gitignore"]
        );
        assert_eq!(files, store.manifest(&project, &second).unwrap());
        assert_eq!(fs::read_dir(&store.depot).unwrap().count(), 3);
        assert!(Timeline::open(&site.path().join("store")).is_err());
        store.delete(&project, &first).unwrap();
        assert!(store.object(&files["loose.bin"].hash).unwrap().exists());
        store.delete(&project, &second).unwrap();
        assert_eq!(fs::read_dir(&store.depot).unwrap().count(), 0);
    }

    #[test]
    fn restores_binary_text_and_missing_files_and_preserves_new_files() {
        let (_site, root, mut store, project) = fixture();
        fs::write(root.join("text"), "old\n").unwrap();
        fs::create_dir(root.join("folder")).unwrap();
        fs::write(root.join("folder/binary"), [0, 25, 255]).unwrap();
        let first = store
            .capture(&project, "Baseline", "Description", &|_| {})
            .unwrap();
        fs::write(root.join("text"), "changed\n").unwrap();
        fs::remove_file(root.join("folder/binary")).unwrap();
        fs::remove_dir(root.join("folder")).unwrap();
        fs::write(root.join("new"), "keep").unwrap();
        let compare = serde_json::to_value(store.compare(&project, &first, None).unwrap()).unwrap();
        assert_eq!(
            (
                compare["added"].as_u64(),
                compare["changed"].as_u64(),
                compare["removed"].as_u64()
            ),
            (Some(1), Some(1), Some(1))
        );
        let plan = store.prepare(&project, &first, None, false).unwrap();
        assert_eq!(plan.operations.len(), 2);
        store.restore(&plan.id, true, false, &|_| {}).unwrap();
        assert_eq!(fs::read(root.join("folder/binary")).unwrap(), [0, 25, 255]);
        assert_eq!(fs::read_to_string(root.join("text")).unwrap(), "old\n");
        assert!(root.join("new").exists());
        let plan = store
            .prepare(&project, &first, Some(&["new".into()]), true)
            .unwrap();
        assert_eq!(
            store
                .restore(&plan.id, true, false, &|_| {})
                .unwrap_err()
                .code(),
            "confirmation_required"
        );
        store.restore(&plan.id, true, true, &|_| {}).unwrap();
        assert!(!root.join("new").exists());
        assert_eq!(
            store
                .history(&project)
                .unwrap()
                .iter()
                .filter(|item| item.kind == "before_restore")
                .count(),
            2
        );
    }

    #[test]
    fn rejects_changed_plan_corrupt_object_and_aliases() {
        let (_site, root, mut store, project) = fixture();
        for path in [
            "../escape",
            "/absolute",
            "a//b",
            "a/..",
            "C:/bad",
            "file:stream",
            "NUL.txt",
            "a\\b",
            "dot.",
        ] {
            assert!(files::relative(path).is_err(), "{path}");
        }
        assert!(store.add(root.parent().unwrap()).is_err());
        fs::write(root.join("original"), "one").unwrap();
        let first = store.capture(&project, "One", "", &|_| {}).unwrap();
        fs::write(root.join("original"), "two").unwrap();
        let plan = store.prepare(&project, &first, None, false).unwrap();
        fs::write(root.join("original"), "three").unwrap();
        assert_eq!(
            store
                .restore(&plan.id, true, false, &|_| {})
                .unwrap_err()
                .code(),
            "file_changed"
        );
        assert_eq!(fs::read_to_string(root.join("original")).unwrap(), "three");
        let snapshot = store.manifest(&project, &first).unwrap();
        let file = store.object(&snapshot["original"].hash).unwrap();
        fs::write(file, "bad").unwrap();
        assert_eq!(
            store
                .prepare(&project, &first, None, false)
                .err()
                .unwrap()
                .code(),
            "integrity"
        );
        fs::hard_link(root.join("original"), root.join("alias")).unwrap();
        assert_eq!(
            store
                .capture(&project, "Alias", "", &|_| {})
                .unwrap_err()
                .code(),
            "unsafe_path"
        );
    }

    #[test]
    fn observed_activity_is_opt_in_and_deduplicated() {
        let (_site, root, mut store, project) = fixture();
        fs::write(root.join("text"), "one").unwrap();
        let event = || Activity {
            cwd: root.clone(),
            session: "test-session".into(),
            turn: "test-turn".into(),
            at: unix_ms() as u64,
            finished: false,
        };
        assert!(!store.observe(event(), &|_| {}).unwrap());
        store.settings(&project, "", true).unwrap();
        std::thread::sleep(Duration::from_millis(20));
        assert!(store.observe(event(), &|_| {}).unwrap());
        assert!(!store.observe(event(), &|_| {}).unwrap());
        let history = store.history(&project).unwrap();
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].kind, "observed_activity");
    }

    #[test]
    fn interrupted_journal_recovers_a_parked_file_and_preserves_a_conflict() {
        let (site, root, mut store, project) = fixture();
        for path in ["a.txt", "z.txt"] {
            fs::write(root.join(path), "original").unwrap();
        }
        let target = store.capture(&project, "Original", "", &|_| {}).unwrap();
        for path in ["a.txt", "z.txt"] {
            fs::write(root.join(path), "working copy").unwrap();
        }
        let backup = store
            .capture(&project, "Before restore", "", &|_| {})
            .unwrap();
        let plan = store.prepare(&project, &target, None, false).unwrap();
        store
            .db()
            .execute(
                "INSERT INTO recovery VALUES(?1,?2,?3,?4,?5,2,'pending')",
                params![
                    plan.id,
                    project,
                    backup,
                    target,
                    serde_json::to_string(&plan.operations).unwrap()
                ],
            )
            .unwrap();
        let parked = root.join(format!(".acc-tm-old-{}-0", plan.id));
        let source = platform::regular(&root.join("a.txt"), true).unwrap();
        platform::move_open(&source, &parked).unwrap();
        drop(source);
        fs::write(root.join("z.txt"), "external edit").unwrap();
        drop(store);
        let mut store = Timeline::open(&site.path().join("store")).unwrap();
        assert_eq!(
            store.rollback(&project, &plan.id, true).unwrap_err().code(),
            "rollback_conflict"
        );
        assert_eq!(
            fs::read_to_string(root.join("a.txt")).unwrap(),
            "working copy"
        );
        assert_eq!(
            fs::read_to_string(root.join("z.txt")).unwrap(),
            "external edit"
        );
        assert!(!parked.exists());
        fs::write(root.join("z.txt"), "working copy").unwrap();
        store.rollback(&project, &plan.id, true).unwrap();
        assert!(store.recoveries(&project).unwrap().is_empty());
    }

    #[test]
    fn locked_file_never_creates_a_partial_checkpoint() {
        use std::os::windows::fs::OpenOptionsExt;
        let (_site, root, mut store, project) = fixture();
        fs::write(root.join("a-readable"), "one").unwrap();
        fs::write(root.join("z-locked"), "two").unwrap();
        let locked = OpenOptions::new()
            .read(true)
            .write(true)
            .share_mode(0)
            .open(root.join("z-locked"))
            .unwrap();
        assert_eq!(
            store
                .capture(&project, "Locked", "", &|_| {})
                .unwrap_err()
                .code(),
            "file_locked"
        );
        assert!(store.history(&project).unwrap().is_empty());
        assert_eq!(fs::read_dir(&store.depot).unwrap().count(), 0);
        drop(locked);
    }

    #[test]
    fn windows_junction_is_neither_followed_nor_restored_through() {
        let (site, root, mut store, project) = fixture();
        let inside = root.join("folder");
        let outside = site.path().join("outside");
        fs::create_dir(&inside).unwrap();
        fs::create_dir(&outside).unwrap();
        fs::write(inside.join("file"), "in scope").unwrap();
        fs::write(outside.join("file"), "outside").unwrap();
        let first = store.capture(&project, "Original", "", &|_| {}).unwrap();
        fs::rename(&inside, site.path().join("previous-folder")).unwrap();
        let outcome = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command",
                "New-Item -ItemType Junction -Path $env:ACC_TEST_JUNCTION_PATH -Target $env:ACC_TEST_JUNCTION_TARGET -ErrorAction Stop | Out-Null"])
            .env("ACC_TEST_JUNCTION_PATH", &inside)
            .env("ACC_TEST_JUNCTION_TARGET", &outside)
            .output().unwrap();
        assert!(outcome.status.success(), "Fixture junction creation failed");
        let second = store
            .capture(&project, "Junction skipped", "", &|_| {})
            .unwrap();
        assert!(store.manifest(&project, &second).unwrap().is_empty());
        assert!(store.prepare(&project, &first, None, false).is_err());
        assert_eq!(fs::read_to_string(outside.join("file")).unwrap(), "outside");
        fs::remove_dir(&inside).unwrap();
    }
}

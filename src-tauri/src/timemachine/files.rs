use super::{platform, Entry, Result, LIMIT, RESERVE};
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashSet},
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

const MAX_FILES: usize = 50_000;

pub fn relative(value: &str) -> Result<&Path> {
    if value.is_empty() || value.len() > 4096 || value.split('/').count() > 64 {
        return Err("unsafe_path".into());
    }
    for part in value.split('/') {
        let upper = part.split('.').next().unwrap_or("").to_ascii_uppercase();
        let device = matches!(
            upper.as_str(),
            "CON" | "NUL" | "AUX" | "PRN" | "CONIN$" | "CONOUT$"
        ) || (upper.starts_with("COM") || upper.starts_with("LPT"))
            && matches!(
                upper.get(3..),
                Some("0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³")
            );
        if part.is_empty()
            || part.ends_with(['.', ' '])
            || device
            || part
                .chars()
                .any(|c| c.is_control() || "\\:*?\"<>|".contains(c))
        {
            return Err("unsafe_path".into());
        }
    }
    Ok(Path::new(value))
}

fn built_in(name: &str, directory: bool) -> bool {
    let name = name.to_ascii_lowercase();
    name.starts_with(".acc-tm-")
        || name == ".env"
        || name.starts_with(".env.")
        || name.starts_with("credentials.")
        || name.starts_with("secrets.")
        || matches!(
            name.as_str(),
            ".git"
                | ".hg"
                | ".svn"
                | ".codex"
                | ".codex.json"
                | ".claude"
                | ".claude.json"
                | ".gemini"
                | ".gemini.json"
                | ".ssh"
                | ".aws"
                | ".gnupg"
                | ".npmrc"
                | ".netrc"
                | ".pypirc"
                | ".envrc"
                | "auth.json"
                | "oauth_creds.json"
                | "client_secret.json"
                | "service-account.json"
                | "credentials"
                | "secrets"
                | "id_rsa"
                | "id_ed25519"
                | "id_ecdsa"
                | "id_dsa"
        )
        || [
            ".pem",
            ".key",
            ".ppk",
            ".pfx",
            ".p12",
            ".keystore",
            ".jks",
            ".kdbx",
            ".tmp",
            ".temp",
            ".swp",
            ".swo",
            ".bak",
            "~",
        ]
        .iter()
        .any(|suffix| name.ends_with(suffix))
        || (directory
            && matches!(
                name.as_str(),
                "node_modules"
                    | "target"
                    | "build"
                    | "dist"
                    | "dist-mobile"
                    | ".gradle"
                    | ".venv"
                    | "__pycache__"
                    | ".cache"
                    | "cache"
                    | "caches"
                    | ".cargo-home"
                    | ".npm-cache"
                    | ".pytest_cache"
                    | ".mypy_cache"
                    | ".audit"
                    | "temp"
                    | "tmp"
            ))
}

pub fn rules(root: &Path, text: &str) -> Result<Gitignore> {
    if text.len() > 256 * 1024 || text.lines().count() > 4096 {
        return Err("rules_too_large".into());
    }
    let mut builder = GitignoreBuilder::new(root);
    builder.case_insensitive(cfg!(windows))?;
    for line in text.lines() {
        builder.add_line(None, line).map_err(|_| "invalid_rules")?;
    }
    Ok(builder.build().map_err(|_| "invalid_rules")?)
}

fn local_rules(dir: &Path) -> Result<Option<Gitignore>> {
    let path = dir.join(".gitignore");
    match fs::symlink_metadata(&path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Ok(meta) if platform::ignored_entry(&meta) => Ok(None),
        Err(error) => Err(error.into()),
        Ok(_) => {
            let mut text = String::new();
            platform::regular(&path, false)?
                .take(256 * 1024 + 1)
                .read_to_string(&mut text)?;
            Ok(Some(rules(dir, &text)?))
        }
    }
}

fn excluded(stack: &[Gitignore], path: &Path, name: &str, directory: bool) -> bool {
    built_in(name, directory)
        || stack
            .iter()
            .rev()
            .map(|rules| rules.matched(path, directory))
            .find(|result| !result.is_none())
            .is_some_and(|result| result.is_ignore())
}

pub fn guarded_parent(
    root: &platform::Directory,
    name: &str,
    create: bool,
) -> Result<(platform::Directory, PathBuf)> {
    let target = root.path.join(relative(name)?);
    let parent = target.parent().ok_or("unsafe_path")?;
    if create {
        let mut current = root.path.clone();
        let mut locks = Vec::new();
        for component in parent.strip_prefix(&root.path)?.components() {
            current.push(component);
            match fs::create_dir(&current) {
                Ok(()) => {}
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error.into()),
            }
            locks.push(platform::directory(&current)?);
        }
        return Ok((platform::Directory::open(parent)?, target));
    }
    Ok((platform::Directory::open(parent)?, target))
}

pub fn allowed(root: &platform::Directory, extra: &str, name: &str) -> Result<bool> {
    allowed_path(root, extra, name, false)
}

pub fn allowed_directory(root: &platform::Directory, extra: &str, name: &str) -> Result<bool> {
    allowed_path(root, extra, name, true)
}

fn allowed_path(
    root: &platform::Directory,
    extra: &str,
    name: &str,
    final_directory: bool,
) -> Result<bool> {
    let name = relative(name)?;
    let mut current = root.path.clone();
    let mut stack = Vec::new();
    let custom = rules(&root.path, extra)?;
    let mut locks = Vec::new();
    let mut components = name.components().peekable();
    while let Some(component) = components.next() {
        match platform::directory(&current) {
            Ok(handle) => {
                locks.push(handle);
                if let Some(local) = local_rules(&current)? {
                    stack.push(local);
                }
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        current.push(component);
        let directory = components.peek().is_some() || final_directory;
        let segment = component.as_os_str().to_str().ok_or("unsafe_path")?;
        if excluded(std::slice::from_ref(&custom), &current, segment, directory)
            || excluded(&stack, &current, segment, directory)
        {
            return Ok(false);
        }
    }
    Ok(true)
}

pub fn hash(mut reader: impl Read, mut output: impl Write, limit: u64) -> Result<Entry> {
    let mut digest = Sha256::new();
    let mut size = 0u64;
    let mut buffer = vec![0u8; 128 * 1024];
    loop {
        let read = reader.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        size += read as u64;
        if size > limit {
            return Err("size_limit".into());
        }
        digest.update(&buffer[..read]);
        output.write_all(&buffer[..read])?;
    }
    Ok(Entry {
        size,
        hash: super::hex(&digest.finalize()),
    })
}

pub fn verify(file: &File, expected: &Entry) -> Result<()> {
    if &hash(file, io::sink(), expected.size)? != expected {
        return Err("integrity".into());
    }
    Ok(())
}

pub fn live_entry(root: &platform::Directory, name: &str) -> Result<Option<Entry>> {
    let (_parent, path) = match guarded_parent(root, name, false) {
        Ok(item) => item,
        Err(error) if error.missing() => return Ok(None),
        Err(error) => return Err(error),
    };
    match platform::regular(&path, false) {
        Ok(file) => Ok(Some(hash(file, io::sink(), LIMIT)?)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

pub fn scan(
    root: &platform::Directory,
    extra: &str,
    ingest: impl FnMut(&File) -> Result<Entry>,
) -> Result<BTreeMap<String, Entry>> {
    struct Walk<F> {
        custom: Gitignore,
        inherited: Vec<Gitignore>,
        files: BTreeMap<String, Entry>,
        paths: HashSet<String>,
        ingest: F,
        visited: usize,
    }
    impl<F: FnMut(&File) -> Result<Entry>> Walk<F> {
        fn walk(&mut self, path: &Path, prefix: &str, depth: usize) -> Result<()> {
            if depth >= 64 {
                return Err("size_limit".into());
            }
            let _guard = platform::directory(path)?;
            let count = self.inherited.len();
            self.inherited.extend(local_rules(path)?);
            for entry in fs::read_dir(path)? {
                let entry = entry?;
                self.visited += 1;
                if self.visited > 2 * MAX_FILES {
                    return Err("size_limit".into());
                }
                let name = entry.file_name().into_string().map_err(|_| "unsafe_path")?;
                let full = entry.path();
                let metadata = fs::symlink_metadata(&full)?;
                if platform::ignored_entry(&metadata)
                    || excluded(
                        std::slice::from_ref(&self.custom),
                        &full,
                        &name,
                        metadata.is_dir(),
                    )
                    || excluded(&self.inherited, &full, &name, metadata.is_dir())
                {
                    continue;
                }
                let key = if prefix.is_empty() {
                    name
                } else {
                    format!("{prefix}/{name}")
                };
                relative(&key)?;
                if !self.paths.insert(key.to_lowercase()) {
                    return Err("path_conflict".into());
                }
                if metadata.is_dir() {
                    self.walk(&full, &key, depth + 1)?;
                } else if metadata.is_file() {
                    if self.files.len() == MAX_FILES {
                        return Err("size_limit".into());
                    }
                    let file = platform::regular(&full, false)?;
                    let before = file.metadata()?;
                    let value = (self.ingest)(&file)?;
                    let after = file.metadata()?;
                    if before.len() != value.size
                        || before.len() != after.len()
                        || before.modified()? != after.modified()?
                        || platform::identity(&file)?
                            != platform::identity(&platform::regular(&full, false)?)?
                    {
                        return Err("file_changed".into());
                    }
                    self.files.insert(key, value);
                }
            }
            self.inherited.truncate(count);
            Ok(())
        }
    }
    let mut walk = Walk {
        custom: rules(&root.path, extra)?,
        inherited: Vec::new(),
        files: BTreeMap::new(),
        paths: HashSet::new(),
        ingest,
        visited: 0,
    };
    walk.walk(&root.path, "", 0)?;
    Ok(walk.files)
}

pub fn copy_budget(path: &Path, size: u64) -> Result<()> {
    if platform::free_space(path)?.saturating_sub(RESERVE) < size {
        return Err("disk_space".into());
    }
    Ok(())
}

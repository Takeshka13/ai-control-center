use super::ToolId;
use serde::Deserialize;
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

pub struct Installation {
    pub version: Option<String>,
    pub source: &'static str,
}

pub struct Catalog {
    home: Option<PathBuf>,
    last_refresh: Option<Instant>,
    pub installations: HashMap<ToolId, Installation>,
}

impl Catalog {
    pub fn new(home: Option<PathBuf>) -> Self {
        Self {
            home,
            last_refresh: None,
            installations: HashMap::new(),
        }
    }

    pub fn refresh(&mut self, manual: bool) {
        if !manual
            && self
                .last_refresh
                .is_some_and(|last| last.elapsed() < Duration::from_secs(60))
        {
            return;
        }
        self.last_refresh = Some(Instant::now());
        let paths = std::env::var_os("PATH")
            .iter()
            .flat_map(std::env::split_paths)
            .take(160)
            .collect::<Vec<_>>();
        let app_data = std::env::var_os("APPDATA").map(PathBuf::from);
        let local_data = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
        self.installations = detect(
            self.home.as_deref(),
            &paths,
            app_data.as_deref(),
            local_data.as_deref(),
        );
    }
}

fn detect(
    home: Option<&Path>,
    paths: &[PathBuf],
    app_data: Option<&Path>,
    local_data: Option<&Path>,
) -> HashMap<ToolId, Installation> {
    let mut found = HashMap::new();
    for (id, command, package) in [
        (ToolId::CodexCli, "codex", Some("@openai/codex")),
        (
            ToolId::ClaudeCode,
            "claude",
            Some("@anthropic-ai/claude-code"),
        ),
        (ToolId::GeminiCli, "gemini", Some("@google/gemini-cli")),
        (ToolId::Ollama, "ollama", None),
        (ToolId::OpenCode, "opencode", Some("opencode-ai")),
        (ToolId::FreeLlmApi, "freellmapi", None),
    ] {
        let fallback = home.into_iter().map(|root| root.join(".local/bin")).chain(
            local_data
                .into_iter()
                .map(|root| root.join("Programs/Ollama")),
        );
        let path = paths
            .iter()
            .cloned()
            .chain(fallback)
            .find_map(|dir| command_file(&dir, command));
        let version = package.and_then(|package| {
            app_data
                .into_iter()
                .map(|root| root.join("npm/node_modules"))
                .chain(
                    home.into_iter()
                        .map(|root| root.join(".npm-global/lib/node_modules")),
                )
                .find_map(|root| {
                    manifest(&root.join(package).join("package.json")).and_then(|item| item.version)
                })
        });
        if path.is_some() || version.is_some() {
            found.insert(
                id,
                Installation {
                    version: version.or_else(|| path.as_deref().and_then(file_version)),
                    source: if path.is_some() {
                        "executable"
                    } else {
                        "package_manifest"
                    },
                },
            );
        }
    }
    for (id, publisher, name) in [
        (ToolId::CodexVscode, "openai", "chatgpt"),
        (ToolId::Cline, "saoudrizwan", "claude-dev"),
    ] {
        let versions = home
            .into_iter()
            .flat_map(|home| {
                [
                    home.join(".vscode/extensions"),
                    home.join(".vscode-insiders/extensions"),
                ]
            })
            .filter_map(|path| fs::read_dir(path).ok())
            .flatten()
            .filter_map(Result::ok)
            .filter(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with(&format!("{publisher}.{name}-"))
            })
            .filter_map(|entry| manifest(&entry.path().join("package.json")))
            .filter(|item| item.name == name && item.publisher.as_deref() == Some(publisher));
        if let Some(item) = versions.max_by_key(|item| item.version.as_deref().map(version_order)) {
            found.insert(
                id,
                Installation {
                    version: item.version,
                    source: "extension_manifest",
                },
            );
        }
    }
    found
}

fn version_order(value: &str) -> Vec<u32> {
    value
        .split('-')
        .next()
        .unwrap_or("")
        .split('.')
        .map(|part| part.parse().unwrap_or(0))
        .collect()
}

fn command_file(dir: &Path, command: &str) -> Option<PathBuf> {
    let suffixes = if cfg!(windows) {
        &[".exe", ".cmd", ".ps1", ""][..]
    } else {
        &[""][..]
    };
    suffixes
        .iter()
        .map(|suffix| dir.join(format!("{command}{suffix}")))
        .find(|path| path.is_file())
}

#[derive(Deserialize)]
struct Manifest {
    name: String,
    publisher: Option<String>,
    version: Option<String>,
}

fn manifest(path: &Path) -> Option<Manifest> {
    if fs::metadata(path).ok()?.len() > 2 * 1024 * 1024 {
        return None;
    }
    let mut item: Manifest = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
    item.version = item.version.as_deref().and_then(super::codex::identifier);
    Some(item)
}

#[cfg(not(windows))]
fn file_version(_: &Path) -> Option<String> {
    None
}

#[cfg(windows)]
fn file_version(path: &Path) -> Option<String> {
    use std::{ffi::c_void, os::windows::ffi::OsStrExt};
    use windows::core::{w, PCWSTR};
    use windows::Win32::Storage::FileSystem::{
        GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW, VS_FIXEDFILEINFO,
    };
    if !path.extension()?.to_str()?.eq_ignore_ascii_case("exe") {
        return None;
    }
    let file: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let name = PCWSTR::from_raw(file.as_ptr());
    // The UTF-16 path and version buffer live through both Windows calls.
    unsafe {
        let size = GetFileVersionInfoSizeW(name, None);
        if size == 0 || size > 1_048_576 {
            return None;
        }
        let mut bytes = vec![0_u32; (size as usize).div_ceil(4)];
        GetFileVersionInfoW(name, None, size, bytes.as_mut_ptr().cast()).ok()?;
        let mut data: *mut c_void = std::ptr::null_mut();
        let mut length = 0;
        if !VerQueryValueW(bytes.as_ptr().cast(), w!(r"\"), &mut data, &mut length).as_bool()
            || length < size_of::<VS_FIXEDFILEINFO>() as u32
            || data.is_null()
        {
            return None;
        }
        let info = data.cast::<VS_FIXEDFILEINFO>().read_unaligned();
        let (major, minor, patch, build) = (
            info.dwProductVersionMS >> 16,
            info.dwProductVersionMS & 0xFFFF,
            info.dwProductVersionLS >> 16,
            info.dwProductVersionLS & 0xFFFF,
        );
        (major != 0 || minor != 0 || patch != 0 || build != 0)
            .then(|| format!("{major}.{minor}.{patch}.{build}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_commands_and_only_verified_extension_manifests() {
        let tmp = tempfile::tempdir().unwrap();
        let base = tmp.path();
        let bin = base.join("bin");
        fs::create_dir(&bin).unwrap();
        fs::write(bin.join("codex"), "").unwrap();
        let extensions = base.join(".vscode/extensions");
        for (dir, data) in [
            (
                "openai.chatgpt-2.9.0",
                r#"{"publisher":"openai","name":"chatgpt","version":"2.9.0"}"#,
            ),
            (
                "openai.chatgpt-2.11.0",
                r#"{"publisher":"openai","name":"chatgpt","version":"2.11.0"}"#,
            ),
            (
                "saoudrizwan.claude-dev-9.0",
                r#"{"publisher":"another","name":"claude-dev","version":"9.0"}"#,
            ),
        ] {
            fs::create_dir_all(extensions.join(dir)).unwrap();
            fs::write(extensions.join(dir).join("package.json"), data).unwrap();
        }
        let results = detect(Some(base), &[bin], None, None);
        assert_eq!(results.len(), 2);
        assert_eq!(
            results[&ToolId::CodexVscode].version.as_deref(),
            Some("2.11.0")
        );
        assert!(results.contains_key(&ToolId::CodexCli));
    }
}

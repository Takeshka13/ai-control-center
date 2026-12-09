use super::{elapsed, Category, Check, Rule, Status};
use crate::timemachine::platform;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    fs::File,
    io::Read,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    path::{Path, PathBuf},
    time::Instant,
};

const CAP: u64 = 128_000;

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Format {
    Codex,
    Claude,
    Vscode,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Target {
    pub address: IpAddr,
    pub port: u16,
    pub path: Option<&'static str>,
    pub free_llm_api: bool,
}

impl Format {
    pub fn allows(self, path: &Path) -> bool {
        let name = path
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or_default();
        match self {
            Self::Codex => name.eq_ignore_ascii_case("config.toml"),
            Self::Claude => [".mcp.json", ".claude.json"]
                .iter()
                .any(|file| name.eq_ignore_ascii_case(file)),
            Self::Vscode => ["mcp.json", "mcp-config.json", ".mcp.json"]
                .iter()
                .any(|file| name.eq_ignore_ascii_case(file)),
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Codex => "Codex",
            Self::Claude => "Claude Code",
            Self::Vscode => "VS Code",
        }
    }
}

pub fn guarded(path: &Path) -> std::io::Result<File> {
    if !path.is_absolute()
        || !platform::fixed_local(path)
        || path.components().any(|part| match part {
            std::path::Component::ParentDir => true,
            std::path::Component::Normal(name) => name.to_string_lossy().contains(':'),
            _ => false,
        })
    {
        return Err(std::io::Error::other("local file required"));
    }
    let parent = path
        .parent()
        .ok_or_else(|| std::io::Error::other("invalid path"))?;
    let _locks = platform::Directory::open(parent)?;
    platform::regular(path, false)
}

pub fn defaults() -> Vec<(Format, PathBuf)> {
    let mut paths = Vec::new();
    if let Some(home) = std::env::var_os("USERPROFILE").map(PathBuf::from) {
        paths.push((
            Format::Codex,
            std::env::var_os("CODEX_HOME")
                .map_or_else(|| home.join(".codex"), PathBuf::from)
                .join("config.toml"),
        ));
        paths.push((Format::Claude, home.join(".claude.json")));
        paths.push((
            Format::Vscode,
            std::env::var_os("COPILOT_HOME")
                .map_or_else(|| home.join(".copilot"), PathBuf::from)
                .join("mcp-config.json"),
        ));
    }
    if let Some(appdata) = std::env::var_os("APPDATA") {
        paths.push((
            Format::Vscode,
            PathBuf::from(appdata).join("Code/User/mcp.json"),
        ));
    }
    paths
}

pub fn inspect(format: Format, path: &Path) -> (Vec<Check>, Vec<Target>) {
    let start = Instant::now();
    let mut text = String::new();
    let parsed = if !format.allows(path) {
        Err(Rule::InvalidConfig)
    } else {
        (|| {
            if !path.is_absolute() || !platform::fixed_local(path) {
                return Err(Rule::InvalidConfig);
            }
            guarded(path)
                .map_err(|error| {
                    if error.kind() == std::io::ErrorKind::NotFound {
                        Rule::ConfigMissing
                    } else {
                        Rule::InvalidConfig
                    }
                })?
                .take(CAP + 1)
                .read_to_string(&mut text)
                .map_err(|_| Rule::InvalidConfig)?;
            if text.len() as u64 > CAP {
                return Err(Rule::InvalidConfig);
            }
            parse(format, &text).ok_or(Rule::InvalidConfig)
        })()
    };
    match parsed {
        Ok(data) => {
            let (mut checks, targets) = entries(format, &data);
            for item in &mut checks {
                item.elapsed_ms = elapsed(start);
            }
            (checks, targets)
        }
        Err(rule) => {
            let mut item = Check::new(
                "config",
                Category::Mcp,
                rule,
                if rule == Rule::ConfigMissing {
                    Status::NotChecked
                } else {
                    Status::Error
                },
                "config",
            );
            item.subject = Some(format.label().into());
            item.elapsed_ms = elapsed(start);
            (vec![item], Vec::new())
        }
    }
}

fn parse(format: Format, text: &str) -> Option<Value> {
    let text = text.trim_start_matches('\u{feff}');
    match format {
        Format::Codex => serde_json::to_value(toml::from_str::<toml::Value>(text).ok()?).ok(),
        Format::Claude => serde_json::from_str(text).ok(),
        Format::Vscode => serde_json::from_str(&jsonc(text)?).ok(),
    }
}

fn jsonc(text: &str) -> Option<String> {
    let mut input = text.chars().peekable();
    let mut output = String::new();
    let mut quote = false;
    let mut comma = false;
    while let Some(c) = input.next() {
        if quote {
            output.push(c);
            if c == '\\' {
                output.push(input.next()?);
            }
            if c == '"' {
                quote = false;
            }
            continue;
        }
        if c == '/' {
            match input.peek() {
                Some('/') => {
                    for next in input.by_ref() {
                        if next == '\n' {
                            break;
                        }
                    }
                    output.push(' ');
                    continue;
                }
                Some('*') => {
                    input.next();
                    loop {
                        if input.next()? == '*' && input.peek() == Some(&'/') {
                            input.next();
                            break;
                        }
                    }
                    output.push(' ');
                    continue;
                }
                _ => {}
            }
        }
        if c == ',' {
            if comma {
                return None;
            }
            comma = true;
            continue;
        }
        if comma && !c.is_whitespace() {
            if c != ']' && c != '}' {
                output.push(',');
            }
            comma = false;
        }
        if c == '"' {
            quote = true;
        }
        output.push(c);
    }
    (!comma && !quote).then_some(output)
}

fn executable(command: &str) -> bool {
    if command.is_empty() || command.len() > 1024 || command.contains(['\n', '\r', '\0']) {
        return false;
    }
    let path = Path::new(command);
    if path.is_absolute() {
        return guarded(path).is_ok();
    }
    if path.components().count() != 1 || command.contains(':') {
        return false;
    }
    std::env::var_os("PATH")
        .into_iter()
        .flat_map(|paths| std::env::split_paths(&paths).collect::<Vec<_>>())
        .take(128)
        .filter(|root| root.is_absolute() && platform::fixed_local(root))
        .any(|root| {
            let candidate = root.join(path);
            guarded(&candidate).is_ok()
                || (path.extension().is_none()
                    && ["exe", "cmd", "bat", "com"]
                        .iter()
                        .any(|ext| guarded(&candidate.with_extension(ext)).is_ok()))
        })
}

fn target(url: &tauri::Url) -> Option<Target> {
    let host = url.host_str()?;
    let address = if host == "localhost" {
        Ipv4Addr::LOCALHOST.into()
    } else {
        host.trim_matches(['[', ']']).parse::<IpAddr>().ok()?
    };
    let port = url.port_or_known_default()?;
    (address.is_loopback() && port > 0 && url.username().is_empty() && url.password().is_none())
        .then_some(Target {
            address,
            port,
            path: None,
            free_llm_api: false,
        })
}

fn entries(format: Format, data: &Value) -> (Vec<Check>, Vec<Target>) {
    let primary = match format {
        Format::Codex => "mcp_servers",
        Format::Claude => "mcpServers",
        Format::Vscode => "servers",
    };
    let map = data.get(primary).or_else(|| {
        if matches!(format, Format::Vscode) {
            data.get("mcpServers")
        } else {
            None
        }
    });
    let valid_root = data.is_object() && map.is_none_or(Value::is_object);
    let mut checks = Vec::new();
    let mut targets = Vec::new();
    for (index, (name, entry)) in map
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .take(32)
        .enumerate()
    {
        let free_llm_api = ["freellmapi", "freellmapi-bridge"]
            .iter()
            .any(|known| name.eq_ignore_ascii_case(known));
        let configured = entry.get("type").and_then(Value::as_str);
        let url = entry.get("url").and_then(Value::as_str);
        let command = entry.get("command").and_then(Value::as_str);
        let mut status = Status::NotChecked;
        let mut rule = Rule::McpPassive;
        if !entry.is_object() {
            rule = Rule::InvalidConfig;
            status = Status::Error;
        } else if entry.get("enabled").and_then(Value::as_bool) == Some(false) {
        } else if configured
            .is_some_and(|kind| !["stdio", "http", "sse", "streamable-http"].contains(&kind))
        {
            rule = Rule::Transport;
            status = Status::Unknown;
        } else if url.is_some() && command.is_some()
            || configured == Some("stdio") && command.is_none()
            || matches!(configured, Some("http" | "sse" | "streamable-http")) && url.is_none()
        {
            rule = Rule::InvalidConfig;
            status = Status::Error;
        } else if let Some(command) = command {
            if entry.get("args").is_some_and(|args| {
                !args
                    .as_array()
                    .is_some_and(|args| args.iter().all(Value::is_string))
            }) {
                rule = Rule::InvalidConfig;
                status = Status::Error;
            } else if let Some(cwd) = entry.get("cwd") {
                if !cwd.as_str().is_some_and(|cwd| {
                    Path::new(cwd).is_absolute()
                        && platform::fixed_local(Path::new(cwd))
                        && platform::Directory::open(Path::new(cwd)).is_ok()
                }) {
                    rule = Rule::WorkingDirectory;
                    status = Status::Warning;
                }
            }
            if status == Status::NotChecked && !executable(command) {
                rule = if Path::new(command).is_absolute() {
                    Rule::MissingExecutable
                } else {
                    Rule::PathLookup
                };
                status = Status::Error;
            }
        } else if let Some(url) = url {
            match tauri::Url::parse(url).ok().filter(|url| {
                matches!(url.scheme(), "http" | "https")
                    && url.host_str().is_some()
                    && url.username().is_empty()
                    && url.password().is_none()
            }) {
                Some(url) => {
                    if let Some(mut target) = target(&url) {
                        target.free_llm_api = free_llm_api;
                        if url.scheme() == "http"
                            && url.query().is_none()
                            && url.fragment().is_none()
                            && configured != Some("sse")
                            && [
                                "headers",
                                "http_headers",
                                "env_http_headers",
                                "bearer_token_env_var",
                            ]
                            .iter()
                            .all(|key| entry.get(key).is_none())
                        {
                            target.path = ["/", "/mcp", "/api/mcp", "/rpc"]
                                .into_iter()
                                .find(|path| *path == url.path());
                        }
                        if !targets.contains(&target) {
                            targets.push(target);
                        }
                    }
                }
                None => {
                    rule = Rule::InvalidConfig;
                    status = Status::Error;
                }
            }
        } else {
            rule = Rule::InvalidConfig;
            status = Status::Error;
        }
        let env = entry
            .get("env")
            .and_then(Value::as_object)
            .map_or(0, serde_json::Map::len)
            + entry
                .get("env_vars")
                .and_then(Value::as_array)
                .map_or(0, Vec::len)
            + usize::from(entry.get("bearer_token_env_var").is_some())
            + entry
                .get("env_http_headers")
                .and_then(Value::as_object)
                .map_or(0, serde_json::Map::len)
            + entry
                .get("headers")
                .and_then(Value::as_object)
                .map_or(0, |values| {
                    values
                        .values()
                        .filter(|value| value.as_str().is_some_and(|text| text.contains("${")))
                        .count()
                });
        let mut check = Check::new(
            format!("mcp-{}", index + 1),
            Category::Mcp,
            rule,
            status,
            "config",
        )
        .number("env", env as u64);
        check.subject = Some(if free_llm_api {
            format!("FreeLLMAPI · {} #{}", format.label(), index + 1)
        } else {
            format!("{} #{}", format.label(), index + 1)
        });
        checks.push(check);
    }
    if checks.is_empty() {
        let mut item = Check::new(
            "config",
            Category::Mcp,
            if valid_root {
                Rule::McpPassive
            } else {
                Rule::InvalidConfig
            },
            if valid_root {
                Status::NotChecked
            } else {
                Status::Error
            },
            "config",
        );
        item.subject = Some(format.label().into());
        checks.push(item);
    }
    (checks, targets)
}

pub async fn probe(
    candidate: Target,
    cancelled: &tokio::sync::watch::Sender<bool>,
) -> Result<Check, &'static str> {
    if !candidate.address.is_loopback() || candidate.port == 0 {
        return Err("scope");
    }
    bounded_probe(
        candidate,
        cancelled,
        std::time::Duration::from_secs(2),
        tokio::net::TcpStream::connect(SocketAddr::new(candidate.address, candidate.port)),
    )
    .await
}

async fn bounded_probe<T>(
    candidate: Target,
    cancelled: &tokio::sync::watch::Sender<bool>,
    timeout: std::time::Duration,
    connect: impl std::future::Future<Output = std::io::Result<T>>,
) -> Result<Check, &'static str> {
    let mut stop = cancelled.subscribe();
    if *stop.borrow() {
        return Err("cancelled");
    }
    let start = Instant::now();
    let future = tokio::time::timeout(timeout, connect);
    let result =
        tokio::select! { biased; _=stop.changed()=>return Err("cancelled"), result=future=>result };
    let (rule, status) = match result {
        Ok(Ok(_)) => (Rule::SocketAvailable, Status::Healthy),
        Ok(Err(_)) => (Rule::SocketError, Status::Warning),
        Err(_) => (Rule::McpTimeout, Status::Warning),
    };
    let mut item = Check::new("active-port", Category::Mcp, rule, status, "tcp")
        .number("port", u64::from(candidate.port));
    item.elapsed_ms = elapsed(start);
    Ok(item)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{future, time::Duration};

    #[test]
    fn config_formats_require_known_types_and_hide_all_values() {
        let fixtures = [
            (Format::Codex, "[mcp_servers.fixture]\ncommand = 'aco-fixture-tool-missing'\n[mcp_servers.fixture.env]\nTEST = 'SECRET_FIXTURE'"),
            (Format::Claude, r#"{"mcpServers":{"fixture":{"command":"aco-fixture-tool-missing","env":{"TEST":"SECRET_FIXTURE"}}}}"#),
            (Format::Vscode, r#"{"servers":{ /* comment */ "fixture":{"type":"stdio","command":"aco-fixture-tool-missing","env":{"TEST":"SECRET_FIXTURE"},},},}"#),
        ];
        for (format, text) in fixtures {
            let (checks, targets) = entries(format, &parse(format, text).unwrap());
            assert!(targets.is_empty());
            assert_eq!(checks[0].rule, Rule::PathLookup);
            assert_eq!(checks[0].values["env"], 1);
            let report = serde_json::to_string(&checks).unwrap();
            for value in ["SECRET_FIXTURE", "aco-fixture-tool-missing", "TEST"] {
                assert!(!report.contains(value));
            }
        }
        assert!(parse(Format::Vscode, r#"{"servers":{/* unfinished}"#).is_none());
    }

    #[test]
    fn only_direct_loopback_targets_are_offered() {
        let input = |url: &str| tauri::Url::parse(url).unwrap();
        assert!(target(&input("http://127.0.0.1:8080/mcp")).is_some());
        assert!(target(&input("https://[::1]:8080/mcp")).is_some());
        for url in [
            "https://example.test/mcp",
            "http://127.0.0.1.example.test",
            "http://name:secret@127.0.0.1:80/",
        ] {
            assert!(target(&input(url)).is_none());
        }
    }

    #[cfg(windows)]
    #[test]
    fn passive_inspection_does_not_run_a_configured_command() {
        let project = tempfile::tempdir_in(std::env::current_dir().unwrap()).unwrap();
        let command = project.path().join("mcp-fixture.cmd");
        let marker = project.path().join("started.txt");
        std::fs::write(
            &command,
            format!("@echo started > \"{}\"", marker.display()),
        )
        .unwrap();
        let file = project.path().join("config.toml");
        std::fs::write(
            &file,
            format!("[mcp_servers.fixture]\ncommand = '{}'", command.display()),
        )
        .unwrap();
        assert!(guarded(&file).is_ok());
        let (checks, targets) = inspect(Format::Codex, &file);
        assert_eq!(checks[0].rule, Rule::McpPassive);
        assert_eq!(checks[0].status, Status::NotChecked);
        assert!(!marker.exists());
        assert!(targets.is_empty());
    }

    #[tokio::test]
    async fn probe_sends_no_request_and_rejects_nonloopback_targets() {
        use tokio::io::AsyncReadExt;
        let sender = tokio::sync::watch::channel(false).0;
        let server = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = server.local_addr().unwrap().port();
        let check = probe(
            Target {
                address: Ipv4Addr::LOCALHOST.into(),
                port,
                path: None,
                free_llm_api: false,
            },
            &sender,
        )
        .await
        .unwrap();
        assert_eq!(check.rule, Rule::SocketAvailable);
        let (mut client, _) = server.accept().await.unwrap();
        assert_eq!(client.read(&mut [0]).await.unwrap(), 0);
        assert!(matches!(
            probe(
                Target {
                    address: Ipv4Addr::UNSPECIFIED.into(),
                    port,
                    path: None,
                    free_llm_api: false,
                },
                &sender
            )
            .await,
            Err("scope")
        ));
    }

    #[tokio::test]
    async fn probe_is_bounded_and_cancelled() {
        let sender = tokio::sync::watch::channel(false).0;
        let target = Target {
            address: Ipv4Addr::LOCALHOST.into(),
            port: 80,
            path: None,
            free_llm_api: false,
        };
        let pending = future::pending::<std::io::Result<()>>;
        let result = bounded_probe(target, &sender, Duration::from_millis(5), pending())
            .await
            .unwrap();
        assert_eq!(result.rule, Rule::McpTimeout);
        let (result, _) = tokio::join!(
            bounded_probe(target, &sender, Duration::from_secs(1), pending()),
            async {
                tokio::task::yield_now().await;
                sender.send_replace(true);
            }
        );
        assert!(matches!(result, Err("cancelled")));
    }
}

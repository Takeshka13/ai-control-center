use super::{Adapter, Execution, JobInput, Outcome, Reporter};
use serde_json::{json, Value};
use std::{
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    process::{Child, ChildStdin, Command},
    sync::watch,
};

const MAX_LINE: usize = 2 * 1024 * 1024;
const MAX_RESULT: usize = 16 * 1024;

pub(super) struct Codex(Option<PathBuf>);

impl Codex {
    pub fn discover() -> Self {
        #[cfg(all(windows, target_arch = "x86_64"))]
        let binary = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .map(|dir| dir.join("npm/node_modules/@openai/codex/node_modules/@openai/codex-win32-x64/vendor/x86_64-pc-windows-msvc/bin/codex.exe"))
            .into_iter()
            .chain(std::env::var_os("PATH").iter().flat_map(std::env::split_paths)
                .filter(|dir| dir.is_absolute())
                .map(|dir| dir.join("codex.exe")))
            .find_map(|file| file.canonicalize().ok().filter(|path| path.is_file()));
        #[cfg(not(all(windows, target_arch = "x86_64")))]
        let binary = None;
        Self(binary)
    }

    fn command(binary: &Path) -> Command {
        let mut command = Command::new(binary);
        command.args([
            "app-server",
            "--listen",
            "stdio://",
            "--disable",
            "hooks",
            "--disable",
            "multi_agent",
            "--disable",
            "multi_agent_v2",
            "--disable",
            "skill_mcp_dependency_install",
            "--disable",
            "apps",
            "-c",
            "mcp_servers={}",
            "-c",
            "apps={}",
            "-c",
            "web_search=\"disabled\"",
        ]);
        command
            .env_remove("OPENAI_BASE_URL")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        #[cfg(windows)]
        command.creation_flags(0x08000000);
        command
    }
}

impl Adapter for Codex {
    fn available(&self) -> bool {
        self.0.is_some()
    }

    fn execute<'a>(
        &'a self,
        path: &'a Path,
        input: &'a JobInput,
        report: &'a Reporter,
        mut stop: watch::Receiver<bool>,
    ) -> Execution<'a> {
        Box::pin(async move {
            if *stop.borrow() {
                return Outcome::error("interrupted", "stopped");
            }
            let Some(binary) = self.0.as_ref() else {
                return Outcome::error("failed", "executor");
            };
            if filesystem_contains(path, binary) {
                return Outcome::error("failed", "executor_in_project");
            }
            let Ok(scratch) = tempfile::tempdir() else {
                return Outcome::error("failed", "executor");
            };
            let Ok(mut child) = Self::command(binary).current_dir(scratch.path()).spawn() else {
                return Outcome::error("failed", "executor");
            };
            let Ok(_tree) = contain(&child) else {
                let _ = child.kill().await;
                return Outcome::error("failed", "executor_isolation");
            };
            let Some(stdin) = child.stdin.take() else {
                return Outcome::error("failed", "protocol");
            };
            let Some(stdout) = child.stdout.take() else {
                return Outcome::error("failed", "protocol");
            };
            let mut session = Session {
                stdin,
                stdout: BufReader::new(stdout),
                line: Vec::new(),
                thread: None,
                turn: None,
            };
            let timeout = Duration::from_secs(u64::from(input.timeout_minutes) * 60);
            let outcome = tokio::select! {
                biased;
                _ = stop.changed() => Outcome::error("interrupted", "stopped"),
                result = tokio::time::timeout(timeout, session.run(path, &input.prompt, report)) => match result {
                    Ok(Ok(outcome)) => outcome,
                    Ok(Err(error)) => Outcome::error(error.status, error.code),
                    Err(_) => Outcome::error("interrupted", "timeout"),
                },
            };
            if outcome.status == "interrupted" || outcome.status == "requiresConfirmation" {
                let _ = tokio::time::timeout(Duration::from_secs(2), session.interrupt()).await;
            }
            drop(session);
            let _ = child.kill().await;
            outcome
        })
    }
}

fn filesystem_contains(path: &Path, binary: &Path) -> bool {
    if binary.starts_with(path) {
        return true;
    }
    #[cfg(windows)]
    {
        let mut root = path.to_string_lossy().to_ascii_lowercase();
        if !root.ends_with('\x5c') {
            root.push('\x5c');
        }
        binary
            .to_string_lossy()
            .to_ascii_lowercase()
            .starts_with(&root)
    }
    #[cfg(not(windows))]
    false
}

#[cfg(windows)]
fn contain(child: &Child) -> std::io::Result<std::os::windows::io::OwnedHandle> {
    use std::{mem::size_of_val, os::windows::io::FromRawHandle};
    use windows::Win32::{
        Foundation::HANDLE,
        System::JobObjects::{
            AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
            SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
            JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        },
    };
    let process = child
        .raw_handle()
        .ok_or_else(|| std::io::Error::other("process"))?;
    let job = unsafe { CreateJobObjectW(None, windows::core::PCWSTR::null()) }?;
    let guard = unsafe { std::os::windows::io::OwnedHandle::from_raw_handle(job.0) };
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    unsafe {
        SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
            size_of_val(&limits) as u32,
        )?;
        AssignProcessToJobObject(job, HANDLE(process))?;
    }
    Ok(guard)
}

#[cfg(not(windows))]
fn contain(_: &Child) -> std::io::Result<()> {
    Err(std::io::Error::other("unsupported"))
}

struct Failure {
    status: &'static str,
    code: &'static str,
}

const PROTOCOL: Failure = Failure {
    status: "interrupted",
    code: "protocol",
};

struct Session {
    stdin: ChildStdin,
    stdout: BufReader<tokio::process::ChildStdout>,
    line: Vec<u8>,
    thread: Option<String>,
    turn: Option<String>,
}

impl Session {
    async fn send(&mut self, value: Value) -> std::result::Result<(), Failure> {
        let mut bytes = serde_json::to_vec(&value).map_err(|_| PROTOCOL)?;
        bytes.push(b'\n');
        self.stdin.write_all(&bytes).await.map_err(|_| PROTOCOL)
    }

    async fn read(&mut self) -> std::result::Result<Value, Failure> {
        self.line.clear();
        loop {
            let bytes = self.stdout.fill_buf().await.map_err(|_| PROTOCOL)?;
            if bytes.is_empty() {
                return Err(PROTOCOL);
            }
            let end = bytes.iter().position(|&b| b == b'\n');
            let count = end.map_or(bytes.len(), |i| i + 1);
            if self.line.len() + count > MAX_LINE {
                return Err(PROTOCOL);
            }
            self.line.extend_from_slice(&bytes[..count]);
            self.stdout.consume(count);
            if end.is_some() {
                break;
            }
        }
        serde_json::from_slice(&self.line).map_err(|_| PROTOCOL)
    }

    async fn reply(&mut self, id: u64) -> std::result::Result<Value, Failure> {
        loop {
            let message = self.read().await?;
            if let Some(error) = server_request(&message) {
                return Err(error);
            }
            if message["id"].as_u64() == Some(id) {
                return message.get("result").cloned().ok_or(Failure {
                    status: "failed",
                    code: "request_rejected",
                });
            }
        }
    }

    async fn run(
        &mut self,
        path: &Path,
        prompt: &str,
        report: &Reporter,
    ) -> std::result::Result<Outcome, Failure> {
        self.send(json!({"id":1,"method":"initialize","params":{"clientInfo":{"name":"ai_control_center","version":env!("CARGO_PKG_VERSION")}}})).await?;
        self.reply(1).await?;
        self.send(json!({"method":"initialized"})).await?;
        self.send(json!({"id":2,"method":"thread/start","params":{
            "cwd":path, "sandbox":"read-only", "approvalPolicy":"on-request", "approvalsReviewer":"user",
            "config":{"mcp_servers":{},"apps":{},"web_search":"disabled","features":{"apps":false,"hooks":false,"multi_agent":false,"multi_agent_v2":false,"skill_mcp_dependency_install":false}}
        }})).await?;
        let thread = self.reply(2).await?;
        if thread["sandbox"]["type"] != "readOnly"
            || thread["sandbox"]["networkAccess"] == true
            || thread["approvalPolicy"] != "on-request"
            || thread["approvalsReviewer"] != "user"
            || thread["modelProvider"] != "openai"
            || !thread["cwd"]
                .as_str()
                .is_some_and(|cwd| Path::new(cwd).canonicalize().ok().as_deref() == Some(path))
        {
            return Err(Failure {
                status: "failed",
                code: "executor_policy",
            });
        }
        let id = safe_id(&thread["thread"]["id"]).ok_or(PROTOCOL)?.to_owned();
        self.thread = Some(id.clone());
        report.metadata(None, Some(&id)).map_err(|code| Failure {
            status: "failed",
            code,
        })?;
        let model = safe_id(&thread["model"]);
        self.send(json!({"id":5,"method":"account/rateLimits/read"}))
            .await?;
        match self.reply(5).await {
            Ok(limits) if live_quota_exhausted(&limits, super::now() / 1000) => {
                return Ok(Outcome::error("waitingForQuota", "quota_rejected"));
            }
            Ok(_)
            | Err(Failure {
                code: "request_rejected",
                ..
            }) => {}
            Err(error) => return Err(error),
        }
        self.send(turn_request(&id, prompt)).await?;
        let mut result = None;
        loop {
            let msg = self.read().await?;
            if let Some(error) = server_request(&msg) {
                return Err(error);
            }
            if msg["id"].as_u64() == Some(3) {
                if msg.get("error").is_some() {
                    return Err(Failure {
                        status: "failed",
                        code: "request_rejected",
                    });
                }
                self.turn = safe_id(&msg["result"]["turn"]["id"]).map(str::to_owned);
                if self.turn.is_some() && model.is_some() {
                    let _ = report.usage(model, None);
                }
                continue;
            }
            let params = &msg["params"];
            if params["threadId"].as_str() != Some(&id) {
                continue;
            }
            match msg["method"].as_str() {
                Some("thread/tokenUsage/updated")
                    if self
                        .turn
                        .as_deref()
                        .is_some_and(|id| params["turnId"].as_str() == Some(id)) =>
                {
                    if let Some(total) = params
                        .pointer("/tokenUsage/total/totalTokens")
                        .and_then(Value::as_i64)
                        .filter(|total| (0..=1_000_000_000).contains(total))
                    {
                        let _ = report.usage(None, Some(total));
                    }
                }
                Some("turn/started") => {
                    self.turn = safe_id(&params["turn"]["id"]).map(str::to_owned);
                    if self.turn.is_some() && model.is_some() {
                        let _ = report.usage(model, None);
                    }
                }
                Some("item/completed")
                    if self
                        .turn
                        .as_deref()
                        .is_some_and(|id| params["turnId"].as_str() == Some(id))
                        && params["item"]["type"] == "agentMessage" =>
                {
                    if let Some(text) = params["item"]["text"].as_str() {
                        let end = text.floor_char_boundary(text.len().min(MAX_RESULT));
                        result = Some(text[..end].to_owned());
                    }
                }
                Some("turn/completed")
                    if safe_id(&params["turn"]["id"])
                        .is_some_and(|id| self.turn.as_deref() == Some(id)) =>
                {
                    let turn = &params["turn"];
                    return Ok(match turn["status"].as_str() {
                        Some("completed") => Outcome {
                            status: "completed",
                            error: None,
                            result,
                        },
                        Some("failed") => Outcome::error("failed", failure_code(turn)),
                        Some("interrupted") => Outcome::error("interrupted", "interrupted"),
                        _ => return Err(PROTOCOL),
                    });
                }
                _ => {}
            }
        }
    }

    async fn interrupt(&mut self) -> std::result::Result<(), Failure> {
        if let (Some(thread), Some(turn)) = (&self.thread, &self.turn) {
            self.send(json!({"id":4,"method":"turn/interrupt","params":{"threadId":thread,"turnId":turn}})).await?;
            loop {
                let event = self.read().await?;
                if event["method"] == "turn/completed"
                    && event["params"]["threadId"].as_str() == self.thread.as_deref()
                    && event["params"]["turn"]["id"].as_str() == self.turn.as_deref()
                {
                    break;
                }
            }
        }
        Ok(())
    }
}

fn safe_id(value: &Value) -> Option<&str> {
    value.as_str().filter(|id| {
        !id.is_empty()
            && id.len() <= 80
            && id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
    })
}

fn turn_request(thread: &str, prompt: &str) -> Value {
    json!({"id":3,"method":"turn/start","params":{"threadId":thread,"input":[{"type":"text","text":prompt}]}})
}

fn server_request(message: &Value) -> Option<Failure> {
    if !message.get("id").is_some_and(|id| !id.is_null()) || !message["method"].is_string() {
        return None;
    }
    Some(Failure {
        status: "requiresConfirmation",
        code: "approval_unsupported",
    })
}

fn failure_code(turn: &Value) -> &'static str {
    let info = &turn["error"]["codexErrorInfo"];
    if info == "serverOverloaded" {
        "transient"
    } else if info == "usageLimitExceeded" {
        "quota_rejected"
    } else {
        "codex_failed"
    }
}

fn live_quota_exhausted(response: &Value, epoch_seconds: i64) -> bool {
    let limits = response
        .pointer("/rateLimitsByLimitId/codex")
        .unwrap_or(&response["rateLimits"]);
    response["ordinaryUsageAllowed"] == false
        || limits["spendControlReached"] == true
        || ["primary", "secondary"].iter().any(|key| {
            limits[key]["usedPercent"]
                .as_i64()
                .is_some_and(|used| used >= 100)
                && limits[key]["resetsAt"]
                    .as_i64()
                    .is_none_or(|at| at > epoch_seconds)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prompt_is_json_data_and_executor_never_uses_a_shell() {
        let prompt = "--dangerously-bypass-approvals-and-sandbox\n\" & echo unsafe";
        assert_eq!(
            turn_request("test-session", prompt)["params"]["input"][0]["text"],
            prompt
        );
        let command = Codex::command(Path::new("codex.exe"));
        let args: Vec<_> = command.as_std().get_args().collect();
        assert_eq!(args[0], "app-server");
        assert!(!args
            .iter()
            .any(|arg| arg.to_string_lossy().contains("dangerously")));
        assert!(!args.contains(&std::ffi::OsStr::new(prompt)));
    }

    #[test]
    fn server_requests_never_get_an_approval() {
        assert!(server_request(
            &json!({"id":"a","method":"item/commandExecution/requestApproval"})
        )
        .is_some());
        assert!(server_request(&json!({"id":3,"result":{"turn":{}}})).is_none());
        assert!(server_request(&json!({"method":"turn/completed"})).is_none());
    }

    #[test]
    fn account_quota_blocks_only_confirmed_denials() {
        assert!(live_quota_exhausted(
            &json!({"ordinaryUsageAllowed":false}),
            15
        ));
        let limits = json!({"rateLimitsByLimitId":{"codex":{"secondary":{"usedPercent":100,"resetsAt":20}}}});
        assert!(live_quota_exhausted(&limits, 15));
        assert!(!live_quota_exhausted(&limits, 20));
        assert!(!live_quota_exhausted(&json!({"rateLimits":{}}), 20));
    }
}

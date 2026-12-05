use super::{Resources, ToolId};
use crate::telemetry::{Metric, Process};
use std::collections::HashMap;

pub fn aggregate(rows: &[Process]) -> HashMap<ToolId, Resources> {
    aggregate_with(rows, image_path)
}

fn aggregate_with(
    rows: &[Process],
    image: impl Fn(&Process) -> Option<String>,
) -> HashMap<ToolId, Resources> {
    let by_pid = rows
        .iter()
        .map(|row| (row.pid, row))
        .collect::<HashMap<_, _>>();
    let roots = rows
        .iter()
        .filter_map(|row| classify(row, &image).map(|id| (row.pid, id)))
        .collect::<HashMap<_, _>>();
    let mut result = HashMap::<ToolId, Resources>::new();
    for row in rows {
        let mut ancestor = row;
        for _ in 0..24 {
            if let Some(tool) = roots.get(&ancestor.pid) {
                let resources = result.entry(*tool).or_default();
                resources.count += 1;
                if let Metric::Available(value) = row.cpu_percent {
                    *resources.cpu_percent.get_or_insert(0.0) += f64::from(value);
                    resources.cpu_samples += 1;
                }
                if let Metric::Available(value) = row.memory_bytes {
                    let total = resources.memory_bytes.get_or_insert(0);
                    *total = total.saturating_add(value);
                    resources.memory_samples += 1;
                }
                break;
            }
            let Some(parent) = ancestor.parent_pid.and_then(|pid| by_pid.get(&pid)) else {
                break;
            };
            if parent.pid == ancestor.pid
                || parent.started_at == 0
                || ancestor.started_at < parent.started_at
            {
                break;
            }
            ancestor = parent;
        }
    }
    result
}

fn classify(row: &Process, image: impl Fn(&Process) -> Option<String>) -> Option<ToolId> {
    let Metric::Available(name) = &row.name else {
        return None;
    };
    let name = name.to_ascii_lowercase();
    match name.strip_suffix(".exe").unwrap_or(&name) {
        "codex" => {
            let path = image(row)?.replace('\\', "/").to_ascii_lowercase();
            if path
                .split('/')
                .any(|part| part.starts_with("openai.chatgpt-"))
            {
                Some(ToolId::CodexVscode)
            } else {
                Some(ToolId::CodexCli)
            }
        }
        "claude" => Some(ToolId::ClaudeCode),
        "gemini" => Some(ToolId::GeminiCli),
        "ollama" | "ollama app" => Some(ToolId::Ollama),
        "opencode" => Some(ToolId::OpenCode),
        "freellmapi" => Some(ToolId::FreeLlmApi),
        _ => None,
    }
}

#[cfg(unix)]
fn image_path(row: &Process) -> Option<String> {
    // Linux exposes the executable without reading environment variables or arguments.
    std::fs::read_link(format!("/proc/{}/exe", row.pid))
        .ok()
        .map(|path| path.to_string_lossy().into_owned())
}

#[cfg(not(any(windows, unix)))]
fn image_path(_: &Process) -> Option<String> {
    None
}

#[cfg(windows)]
fn image_path(row: &Process) -> Option<String> {
    use windows::{
        core::PWSTR,
        Win32::{
            Foundation::{CloseHandle, FILETIME},
            System::Threading::{
                GetProcessTimes, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
                PROCESS_QUERY_LIMITED_INFORMATION,
            },
        },
    };
    if row.started_at == 0 {
        return None;
    }
    // Ask only about the already-enumerated Codex PID and confirm its creation time.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, row.pid).ok()?;
        let info = (|| {
            let [mut start, mut end, mut kernel, mut user] = [FILETIME::default(); 4];
            GetProcessTimes(handle, &mut start, &mut end, &mut kernel, &mut user).ok()?;
            let ticks = (u64::from(start.dwHighDateTime) << 32) | u64::from(start.dwLowDateTime);
            let seconds = ticks.checked_sub(116_444_736_000_000_000)? / 10_000_000;
            if seconds != row.started_at {
                return None;
            }
            let mut buffer = vec![0u16; 32_768];
            let mut length = buffer.len() as u32;
            QueryFullProcessImageNameW(
                handle,
                PROCESS_NAME_WIN32,
                PWSTR(buffer.as_mut_ptr()),
                &mut length,
            )
            .ok()?;
            Some(String::from_utf16_lossy(&buffer[..length as usize]))
        })();
        let _ = CloseHandle(handle);
        info
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(pid: u32, parent_pid: Option<u32>, started_at: u64, name: &str) -> Process {
        Process {
            pid,
            parent_pid,
            started_at,
            name: Metric::Available(name.into()),
            cpu_percent: Metric::Available(1.0),
            memory_bytes: Metric::Available(100),
        }
    }

    #[test]
    fn attributes_multiple_extension_hosts_and_excludes_recycled_parents() {
        let rows = [
            row(1, None, 1, "Code.exe"),
            row(2, Some(1), 2, "codex.exe"),
            row(3, Some(2), 3, "helper.exe"),
            row(4, None, 2, "Code.exe"),
            row(5, Some(4), 3, "codex.exe"),
            row(6, Some(5), 1, "older.exe"),
            row(7, Some(4), 3, "codex.exe"),
            row(8, None, 3, "codex-sandbox.exe"),
        ];
        let stats = aggregate_with(&rows, |row| {
            Some(
                if row.pid == 7 {
                    "bin/codex.exe"
                } else {
                    "extensions/openai.chatgpt-1/bin/codex.exe"
                }
                .into(),
            )
        });
        assert_eq!(stats[&ToolId::CodexVscode].count, 3);
        assert_eq!(stats[&ToolId::CodexVscode].cpu_percent, Some(3.0));
        assert_eq!(stats[&ToolId::CodexCli].count, 1);
        assert_eq!(stats.len(), 2);
    }

    #[test]
    fn exact_process_names_work_but_generic_hosts_do_not_prove_a_tool() {
        let rows = [
            row(1, None, 1, "FreeLLMAPI.exe"),
            row(2, None, 2, "node.exe"),
            row(3, None, 3, "codex.exe"),
        ];
        let stats = aggregate_with(&rows, |_| None);
        assert_eq!(stats.len(), 1);
        assert_eq!(stats[&ToolId::FreeLlmApi].count, 1);
    }
}

use super::{Category, Check, Rule, Status};
use crate::telemetry::{Metric, Sample};
use std::collections::BTreeMap;

pub fn collect(sample: Option<&Sample>) -> Check {
    let mut check = Check::new(
        "performance",
        Category::Performance,
        Rule::Performance,
        Status::Unknown,
        "telemetry",
    );
    let Some(sample) = sample else { return check };
    let Metric::Available(ref processes) = sample.processes else {
        return check;
    };
    let Some(root) = processes
        .iter()
        .find(|process| process.pid == std::process::id())
    else {
        return check;
    };
    let mut descendants = BTreeMap::from([(root.pid, root)]);
    for _ in 0..16 {
        let next: Vec<_> = processes
            .iter()
            .filter(|process| {
                !descendants.contains_key(&process.pid)
                    && process
                        .parent_pid
                        .and_then(|pid| descendants.get(&pid))
                        .is_some_and(|parent| {
                            parent.started_at > 0 && parent.started_at <= process.started_at
                        })
            })
            .take(128)
            .collect();
        if next.is_empty() {
            break;
        }
        for process in next {
            descendants.insert(process.pid, process);
        }
    }
    let mut app_processes = Vec::new();
    let mut webviews = 0;
    for process in descendants.values() {
        let webview = matches!(&process.name, Metric::Available(name) if name.eq_ignore_ascii_case("msedgewebview2.exe"));
        if webview {
            webviews += 1;
        }
        if webview || process.pid == root.pid {
            app_processes.push(*process);
        }
    }
    check = check.number("webviews", webviews);
    check.last_at = match sample.measured_at_unix_ms {
        Metric::Available(at) => Some(at),
        _ => None,
    };
    if let Some(working) =
        app_processes
            .iter()
            .try_fold(0_u64, |sum, process| match process.memory_bytes {
                Metric::Available(bytes) => sum.checked_add(bytes),
                _ => None,
            })
    {
        check = check.number("workingBytes", working);
    }
    if let Metric::Available(cores) = sample.cpu.logical_cores {
        if let Some(cpu) = app_processes
            .iter()
            .try_fold(0.0, |sum, process| match process.cpu_percent {
                Metric::Available(value) if value.is_finite() => Some(sum + f64::from(value)),
                _ => None,
            })
            .filter(|_| cores > 0)
        {
            check = check.number(
                "cpuBasisPoints",
                (cpu * 100.0 / cores as f64).round() as u64,
            );
        }
    }
    if let Some(private) = app_processes.iter().try_fold(0_u64, |sum, process| {
        sum.checked_add(private_working_set(process.pid, process.started_at)?)
    }) {
        check = check.number("privateBytes", private);
    }
    if check.values.contains_key("workingBytes") && check.values.contains_key("cpuBasisPoints") {
        check.status = Status::Healthy;
    }
    check
}

#[cfg(windows)]
fn private_working_set(pid: u32, started: u64) -> Option<u64> {
    use windows::Win32::{
        Foundation::{CloseHandle, FILETIME},
        System::{
            ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX2},
            Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
        },
    };
    let bytes = unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let (mut birth, mut exit, mut kernel, mut user) = (
            FILETIME::default(),
            FILETIME::default(),
            FILETIME::default(),
            FILETIME::default(),
        );
        let birth_read =
            GetProcessTimes(process, &mut birth, &mut exit, &mut kernel, &mut user).is_ok();
        let ticks = (u64::from(birth.dwHighDateTime) << 32) | u64::from(birth.dwLowDateTime);
        let same_process = birth_read && ticks / 10_000_000 == started + 11_644_473_600;
        let mut counters = PROCESS_MEMORY_COUNTERS_EX2::default();
        let size = std::mem::size_of_val(&counters) as u32;
        counters.cb = size;
        let read = same_process
            && K32GetProcessMemoryInfo(
                process,
                (&mut counters as *mut PROCESS_MEMORY_COUNTERS_EX2).cast(),
                size,
            )
            .as_bool();
        let _ = CloseHandle(process);
        read.then_some(counters.PrivateWorkingSetSize as u64)
    }?;
    Some(bytes)
}

#[cfg(not(windows))]
fn private_working_set(_: u32, _: u64) -> Option<u64> {
    None
}

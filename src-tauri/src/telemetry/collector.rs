use super::{
    gpu::Adapter, host::HostCounters, Cpu, Disk, Metric, Process, Sample, SystemDetails,
    SCHEMA_VERSION,
};
use std::{
    collections::HashMap,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use sysinfo::{
    CpuRefreshKind, DiskRefreshKind, Disks, Pid, ProcessRefreshKind, ProcessesToUpdate, System,
};

pub struct Collector {
    system: Option<System>,
    counters: HostCounters,
    disks: Option<Disks>,
    last_disk_scan: Option<Instant>,
    gpu: Adapter,
    cpu_model: Metric<String>,
    physical_cores: Metric<usize>,
    os_version: Metric<String>,
    hostname: Metric<String>,
    previous_processes: HashMap<Pid, u64>,
}

impl Collector {
    pub fn new() -> Self {
        let mut system = System::new().ok();
        if let Some(system) = &mut system {
            system.refresh_cpu_list(CpuRefreshKind::nothing());
        }
        let cpu_model = system
            .as_ref()
            .and_then(|system| {
                system
                    .cpus()
                    .iter()
                    .map(|cpu| cpu.brand())
                    .find(|brand| !brand.trim().is_empty())
            })
            .map(|brand| brand.trim().to_owned())
            .into();
        Self {
            system,
            counters: HostCounters::default(),
            disks: Disks::new().ok(),
            last_disk_scan: None,
            gpu: Adapter::new(),
            cpu_model,
            physical_cores: System::physical_core_count()
                .ok()
                .filter(|count| *count > 0)
                .into(),
            os_version: os_version(),
            hostname: text(System::host_name().ok()),
            previous_processes: HashMap::new(),
        }
    }

    pub fn sample(&mut self, revision: u32) -> Sample {
        let mut cpu = Cpu {
            model: self.cpu_model.clone(),
            physical_cores: self.physical_cores.clone(),
            ..Cpu::default()
        };
        let mut memory = super::Memory::default();
        let mut processes = Metric::Unavailable;
        if let Some(system) = &mut self.system {
            let logical = system.cpus().len();
            cpu.logical_cores = (logical > 0).then_some(logical).into();
            cpu.usage_percent = self.counters.cpu_usage(system);
            memory = self.counters.memory(system);
            processes = collect_processes(system, &mut self.previous_processes, logical);
        }
        let gpus = self.gpu.sample();
        let disks = self.collect_disks();
        let measured_at_unix_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()
            .and_then(|time| u64::try_from(time.as_millis()).ok())
            .into();
        Sample {
            schema_version: SCHEMA_VERSION,
            revision,
            measured_at_unix_ms,
            cpu,
            memory,
            gpus,
            disks,
            system: SystemDetails {
                os_version: self.os_version.clone(),
                hostname: self.hostname.clone(),
                uptime_seconds: System::uptime().ok().into(),
            },
            processes,
        }
    }

    fn collect_disks(&mut self) -> Metric<Vec<Disk>> {
        let Some(disks) = &mut self.disks else {
            return Metric::Unavailable;
        };
        let storage = DiskRefreshKind::nothing().with_storage();
        let discover = self
            .last_disk_scan
            .is_none_or(|last| last.elapsed() >= Duration::from_secs(30));
        if discover {
            disks.refresh_specifics(true, storage);
            self.last_disk_scan = Some(Instant::now());
        }
        if disks.is_empty() {
            return Metric::Unavailable;
        }
        let mut volumes = Vec::with_capacity(disks.len());
        for disk in disks {
            let present = (discover || disk.refresh_specifics(storage)) && disk.total_space() > 0;
            volumes.push(Disk {
                mount_point: disk.mount_point().to_string_lossy().into_owned(),
                total_bytes: present.then(|| disk.total_space()).into(),
                available_bytes: (present && disk.available_space() <= disk.total_space())
                    .then(|| disk.available_space())
                    .into(),
            });
        }
        volumes.sort_unstable_by(|a, b| a.mount_point.cmp(&b.mount_point));
        Metric::Available(volumes)
    }
}

fn collect_processes(
    system: &mut System,
    previous: &mut HashMap<Pid, u64>,
    logical: usize,
) -> Metric<Vec<Process>> {
    let updated = system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing()
            .with_cpu()
            .with_memory()
            .without_tasks(),
    );
    if updated == 0 {
        previous.clear();
        return Metric::Unavailable;
    }
    let mut processes = Vec::with_capacity(system.processes().len());
    for (pid, process) in system.processes() {
        let start = process.start_time();
        let ready = logical > 0
            && start != 0
            && previous.get(pid) == Some(&start)
            && process.accumulated_cpu_time() > 0;
        let memory = process.memory();
        processes.push(Process {
            pid: pid.as_u32(),
            parent_pid: process.parent().map(Pid::as_u32),
            started_at: start,
            name: text(Some(process.name().to_string_lossy().into_owned())),
            cpu_percent: percent(ready, process.cpu_usage() / logical.max(1) as f32),
            memory_bytes: (memory > 0).then_some(memory).into(),
        });
    }
    previous.clear();
    previous.extend(
        system
            .processes()
            .iter()
            .map(|(pid, process)| (*pid, process.start_time())),
    );
    processes.sort_unstable_by_key(|process| process.pid);
    Metric::Available(processes)
}

fn text(value: Option<String>) -> Metric<String> {
    value.filter(|value| !value.trim().is_empty()).into()
}

fn os_version() -> Metric<String> {
    let name = System::long_os_version().ok();
    #[cfg(windows)]
    if let Ok(build) = System::kernel_version() {
        return text(Some(match name {
            Some(name) => format!("{name} ({build})"),
            None => format!("Windows ({build})"),
        }));
    }
    text(name.or_else(|| System::os_version().ok()))
}

pub(super) fn percent(ready: bool, value: f32) -> Metric<f32> {
    (ready && value.is_finite() && value >= 0.0)
        .then(|| value.min(100.0))
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_or_unprimed_usage_is_unavailable() {
        assert_eq!(percent(false, 0.0), Metric::Unavailable);
        assert_eq!(percent(true, f32::NAN), Metric::Unavailable);
        assert_eq!(percent(true, -1.0), Metric::Unavailable);
        assert_eq!(percent(true, 0.0), Metric::Available(0.0));
    }
}

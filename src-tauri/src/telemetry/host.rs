use super::{Memory, Metric};
use sysinfo::System;

pub fn memory_from_values(total: u64, available: u64) -> Memory {
    if total == 0 || available > total {
        return Memory::default();
    }
    Memory {
        total_bytes: Metric::Available(total),
        used_bytes: Metric::Available(total - available),
        available_bytes: Metric::Available(available),
    }
}

#[cfg(windows)]
mod windows_host {
    use super::*;
    use std::mem::size_of;
    use windows::Win32::{
        Foundation::FILETIME,
        System::{
            SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX},
            Threading::GetSystemTimes,
        },
    };

    #[derive(Default)]
    pub struct HostCounters(Option<CpuTimes>);

    impl HostCounters {
        pub fn cpu_usage(&mut self, system: &System) -> Metric<f32> {
            // GetSystemTimes only covers the calling thread's processor group on larger hosts.
            if system.cpus().is_empty() || system.cpus().len() > 64 {
                return Metric::Unavailable;
            }
            let current = CpuTimes::read();
            let previous = std::mem::replace(&mut self.0, current);
            previous
                .zip(current)
                .and_then(|(previous, current)| current.percent_since(previous))
                .into()
        }

        pub fn memory(&self, _: &mut System) -> Memory {
            let mut status = MEMORYSTATUSEX {
                dwLength: size_of::<MEMORYSTATUSEX>() as u32,
                ..Default::default()
            };
            // The structure contains its required size and remains writable during the call.
            if unsafe { GlobalMemoryStatusEx(&mut status) }.is_err() {
                return Memory::default();
            }
            memory_from_values(status.ullTotalPhys, status.ullAvailPhys)
        }
    }

    #[derive(Clone, Copy)]
    struct CpuTimes {
        idle: u64,
        kernel: u64,
        user: u64,
    }

    impl CpuTimes {
        fn read() -> Option<Self> {
            let mut idle = FILETIME::default();
            let mut kernel = FILETIME::default();
            let mut user = FILETIME::default();
            // The three outputs are separate, initialized FILETIME values.
            unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.ok()?;
            let ticks = |time: FILETIME| {
                (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime)
            };
            Some(Self {
                idle: ticks(idle),
                kernel: ticks(kernel),
                user: ticks(user),
            })
        }

        fn percent_since(self, previous: Self) -> Option<f32> {
            let kernel = self.kernel.checked_sub(previous.kernel)?;
            let user = self.user.checked_sub(previous.user)?;
            let idle = self.idle.checked_sub(previous.idle)?;
            let total = kernel.checked_add(user)?;
            let busy = total.checked_sub(idle)?;
            (total > 0).then(|| (busy as f64 / total as f64 * 100.0) as f32)
        }
    }

    #[cfg(test)]
    #[test]
    fn computes_busy_percentage_without_treating_missing_ticks_as_idle() {
        let previous = CpuTimes {
            idle: 5,
            kernel: 5,
            user: 0,
        };
        let current = CpuTimes {
            idle: 20,
            kernel: 25,
            user: 5,
        };
        assert_eq!(current.percent_since(previous), Some(40.0));
        assert_eq!(previous.percent_since(previous), None);
        assert_eq!(previous.percent_since(current), None);
    }
}

#[cfg(windows)]
pub use windows_host::HostCounters;

#[cfg(not(windows))]
#[derive(Default)]
pub struct HostCounters {
    primed: bool,
}

#[cfg(not(windows))]
impl HostCounters {
    pub fn cpu_usage(&mut self, system: &mut System) -> Metric<f32> {
        system.refresh_cpu_usage();
        let primed = std::mem::replace(&mut self.primed, true);
        super::collector::percent(
            primed && !system.cpus().is_empty(),
            system.global_cpu_usage(),
        )
    }

    pub fn memory(&self, system: &mut System) -> Memory {
        system.refresh_memory_specifics(sysinfo::MemoryRefreshKind::nothing().with_ram());
        memory_from_values(system.total_memory(), system.available_memory())
    }
}

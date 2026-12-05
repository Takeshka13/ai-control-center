mod collector;
mod gpu;
mod host;
mod monitor;

pub use monitor::Monitor;
use serde::Serialize;

pub const TELEMETRY_EVENT: &str = "acc://system/telemetry";
pub const SCHEMA_VERSION: u32 = 1;

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(tag = "status", content = "value", rename_all = "camelCase")]
pub enum Metric<T> {
    Available(T),
    #[default]
    Unavailable,
}

impl<T> From<Option<T>> for Metric<T> {
    fn from(value: Option<T>) -> Self {
        match value {
            Some(value) => Self::Available(value),
            None => Self::Unavailable,
        }
    }
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Cpu {
    pub model: Metric<String>,
    pub physical_cores: Metric<usize>,
    pub logical_cores: Metric<usize>,
    pub usage_percent: Metric<f32>,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Memory {
    pub total_bytes: Metric<u64>,
    pub used_bytes: Metric<u64>,
    pub available_bytes: Metric<u64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Gpu {
    pub name: Metric<String>,
    pub vendor_id: u32,
    pub usage_percent: Metric<f64>,
    pub vram_total_bytes: Metric<u64>,
    pub vram_used_bytes: Metric<u64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Disk {
    pub mount_point: String,
    pub total_bytes: Metric<u64>,
    pub available_bytes: Metric<u64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Process {
    pub pid: u32,
    #[serde(skip)]
    pub(crate) parent_pid: Option<u32>,
    #[serde(skip)]
    pub(crate) started_at: u64,
    pub name: Metric<String>,
    pub cpu_percent: Metric<f32>,
    pub memory_bytes: Metric<u64>,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemDetails {
    pub os_version: Metric<String>,
    pub hostname: Metric<String>,
    pub uptime_seconds: Metric<u64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sample {
    pub schema_version: u32,
    pub revision: u32,
    pub measured_at_unix_ms: Metric<u64>,
    pub cpu: Cpu,
    pub memory: Memory,
    pub gpus: Metric<Vec<Gpu>>,
    pub disks: Metric<Vec<Disk>>,
    pub system: SystemDetails,
    pub processes: Metric<Vec<Process>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MobileGpu {
    usage_percent: Metric<f64>,
    vram_total_bytes: Metric<u64>,
    vram_used_bytes: Metric<u64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MobileSample {
    schema_version: u32,
    revision: u32,
    measured_at_unix_ms: Metric<u64>,
    cpu_usage_percent: Metric<f32>,
    memory: Memory,
    gpus: Metric<Vec<MobileGpu>>,
}

impl Sample {
    pub fn for_mobile(&self) -> MobileSample {
        let gpus = match &self.gpus {
            Metric::Available(gpus) => Metric::Available(
                gpus.iter()
                    .map(|gpu| MobileGpu {
                        usage_percent: gpu.usage_percent.clone(),
                        vram_total_bytes: gpu.vram_total_bytes.clone(),
                        vram_used_bytes: gpu.vram_used_bytes.clone(),
                    })
                    .collect(),
            ),
            Metric::Unavailable => Metric::Unavailable,
        };
        MobileSample {
            schema_version: 1,
            revision: self.revision,
            measured_at_unix_ms: self.measured_at_unix_ms.clone(),
            cpu_usage_percent: self.cpu.usage_percent.clone(),
            memory: self.memory.clone(),
            gpus,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn unavailable_and_zero_are_distinct() {
        assert_eq!(
            serde_json::to_value(Metric::<u32>::Unavailable).unwrap(),
            json!({"status": "unavailable"})
        );
        assert_eq!(
            serde_json::to_value(Metric::Available(0)).unwrap(),
            json!({"status": "available", "value": 0})
        );
    }

    #[test]
    fn desktop_and_mobile_contracts_have_explicit_fields() {
        let sample = Sample {
            schema_version: SCHEMA_VERSION,
            revision: 3,
            measured_at_unix_ms: Metric::Available(1234),
            cpu: Cpu::default(),
            memory: Memory::default(),
            gpus: Metric::Available(vec![Gpu {
                name: Metric::Available("GPU model".into()),
                vendor_id: 0x1002,
                usage_percent: Metric::Unavailable,
                vram_total_bytes: Metric::Available(1024),
                vram_used_bytes: Metric::Unavailable,
            }]),
            disks: Metric::Unavailable,
            system: SystemDetails {
                hostname: Metric::Available("desktop-host".into()),
                ..SystemDetails::default()
            },
            processes: Metric::Available(vec![Process {
                pid: 12,
                parent_pid: None,
                started_at: 0,
                name: Metric::Available("process name".into()),
                cpu_percent: Metric::Unavailable,
                memory_bytes: Metric::Available(128),
            }]),
        };
        let desktop = serde_json::to_value(&sample).unwrap();
        assert_eq!(desktop["schemaVersion"], 1);
        assert_eq!(desktop["processes"]["value"][0]["pid"], 12);
        assert_eq!(desktop["system"]["hostname"]["value"], "desktop-host");

        assert_eq!(
            serde_json::to_value(sample.for_mobile()).unwrap(),
            json!({
                "schemaVersion": 1, "revision": 3,
                "measuredAtUnixMs": {"status": "available", "value": 1234},
                "cpuUsagePercent": {"status": "unavailable"},
                "memory": {
                    "totalBytes": {"status": "unavailable"},
                    "usedBytes": {"status": "unavailable"},
                    "availableBytes": {"status": "unavailable"}
                },
                "gpus": {"status": "available", "value": [{
                    "usagePercent": {"status": "unavailable"},
                    "vramTotalBytes": {"status": "available", "value": 1024},
                    "vramUsedBytes": {"status": "unavailable"}
                }]}
            })
        );
    }
}

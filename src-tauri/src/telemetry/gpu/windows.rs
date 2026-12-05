use crate::telemetry::{Gpu, Metric};
use std::{collections::HashMap, mem::size_of};
use windows::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::LUID,
        Graphics::Dxgi::{
            CreateDXGIFactory1, IDXGIFactory1, DXGI_ADAPTER_FLAG_REMOTE,
            DXGI_ADAPTER_FLAG_SOFTWARE, DXGI_ERROR_NOT_FOUND,
        },
        System::Performance::{
            PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData,
            PdhGetFormattedCounterArrayW, PdhOpenQueryW, PDH_CSTATUS_NEW_DATA,
            PDH_CSTATUS_VALID_DATA, PDH_FMT, PDH_FMT_COUNTERVALUE, PDH_FMT_COUNTERVALUE_ITEM_W,
            PDH_FMT_DOUBLE, PDH_FMT_LARGE, PDH_HCOUNTER, PDH_HQUERY, PDH_MORE_DATA,
        },
    },
};

type AdapterId = (u32, u32);
type Engine = (AdapterId, u32, u32);

struct Device {
    id: AdapterId,
    name: String,
    vendor_id: u32,
    vram_total_bytes: u64,
}

pub struct Adapter {
    devices: Option<Vec<Device>>,
    query: Option<CounterQuery>,
}

impl Adapter {
    pub fn new() -> Self {
        let devices = enumerate().ok();
        let query = devices
            .as_ref()
            .filter(|devices| !devices.is_empty())
            .and_then(|_| CounterQuery::new());
        Self { devices, query }
    }

    pub fn sample(&mut self) -> Metric<Vec<Gpu>> {
        let Some(devices) = &self.devices else {
            return Metric::Unavailable;
        };
        let (engine, memory) = self
            .query
            .as_mut()
            .map(CounterQuery::sample)
            .unwrap_or_default();

        let mut busiest = HashMap::<AdapterId, f64>::new();
        for ((id, _, _), usage) in engine {
            let usage = usage.min(100.0);
            busiest
                .entry(id)
                .and_modify(|previous| *previous = previous.max(usage))
                .or_insert(usage);
        }
        let mut dedicated = HashMap::<AdapterId, u64>::new();
        for ((id, _), usage) in memory {
            let total = dedicated.entry(id).or_default();
            *total = total.saturating_add(usage);
        }
        Metric::Available(
            devices
                .iter()
                .map(|device| Gpu {
                    name: (!device.name.is_empty())
                        .then(|| device.name.clone())
                        .into(),
                    vendor_id: device.vendor_id,
                    usage_percent: busiest.get(&device.id).copied().into(),
                    vram_total_bytes: Metric::Available(device.vram_total_bytes),
                    vram_used_bytes: dedicated.get(&device.id).copied().into(),
                })
                .collect(),
        )
    }
}

fn enumerate() -> windows::core::Result<Vec<Device>> {
    // DXGI owns the adapter interfaces. Only plain metadata survives this function.
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1()?;
        let mut devices = Vec::new();
        for index in 0.. {
            let adapter = match factory.EnumAdapters1(index) {
                Ok(adapter) => adapter,
                Err(error) if error.code() == DXGI_ERROR_NOT_FOUND => break,
                Err(error) => return Err(error),
            };
            let description = adapter.GetDesc1()?;
            if description.Flags
                & (DXGI_ADAPTER_FLAG_SOFTWARE.0 | DXGI_ADAPTER_FLAG_REMOTE.0) as u32
                != 0
            {
                continue;
            }
            let end = description
                .Description
                .iter()
                .position(|value| *value == 0)
                .unwrap_or(description.Description.len());
            let LUID { LowPart, HighPart } = description.AdapterLuid;
            devices.push(Device {
                id: (HighPart as u32, LowPart),
                name: String::from_utf16_lossy(&description.Description[..end]),
                vendor_id: description.VendorId,
                vram_total_bytes: description.DedicatedVideoMemory as u64,
            });
        }
        Ok(devices)
    }
}

struct CounterQuery {
    handle: PDH_HQUERY,
    engine: Option<PDH_HCOUNTER>,
    memory: Option<PDH_HCOUNTER>,
    primed: bool,
    buffer: Vec<PDH_FMT_COUNTERVALUE_ITEM_W>,
}

type EngineUsages = HashMap<Engine, f64>;
type DedicatedUsages = HashMap<(AdapterId, u32), u64>;

impl CounterQuery {
    fn new() -> Option<Self> {
        let mut handle = PDH_HQUERY::default();
        // A null data source opens a live query on this computer.
        if unsafe { PdhOpenQueryW(PCWSTR::null(), 0, &mut handle) } != 0 {
            return None;
        }
        let engine = add_counter(handle, w!(r"\GPU Engine(*)\Utilization Percentage"));
        let memory = add_counter(handle, w!(r"\GPU Adapter Memory(*)\Dedicated Usage"));
        Some(Self {
            handle,
            engine,
            memory,
            primed: false,
            buffer: Vec::new(),
        })
    }

    fn sample(&mut self) -> (EngineUsages, DedicatedUsages) {
        // The handle remains valid for the lifetime of this worker-owned query.
        if unsafe { PdhCollectQueryData(self.handle) } != 0 {
            self.primed = false;
            return Default::default();
        }
        let mut engines = HashMap::new();
        if let Some(counter) = self.engine.filter(|_| self.primed) {
            read_counter(counter, PDH_FMT_DOUBLE, &mut self.buffer, |name, value| {
                // PDH_FMT_DOUBLE selects the doubleValue union member.
                let percent = unsafe { value.Anonymous.doubleValue };
                let Some((id, node, Some(engine))) = instance(name) else {
                    return;
                };
                if percent.is_finite() && percent >= 0.0 {
                    *engines.entry((id, node, engine)).or_default() += percent;
                }
            });
        }
        self.primed = true;

        let mut memory = HashMap::new();
        if let Some(counter) = self.memory {
            read_counter(counter, PDH_FMT_LARGE, &mut self.buffer, |name, value| {
                // PDH_FMT_LARGE selects the largeValue union member.
                let value = unsafe { value.Anonymous.largeValue };
                if let (Some((id, node, _)), Ok(bytes)) = (instance(name), u64::try_from(value)) {
                    memory
                        .entry((id, node))
                        .and_modify(|prior: &mut u64| *prior = (*prior).max(bytes))
                        .or_insert(bytes);
                }
            });
        }
        (engines, memory)
    }
}

impl Drop for CounterQuery {
    fn drop(&mut self) {
        // Closing the query also releases its counter handles.
        unsafe { PdhCloseQuery(self.handle) };
    }
}

fn add_counter(handle: PDH_HQUERY, path: PCWSTR) -> Option<PDH_HCOUNTER> {
    let mut counter = PDH_HCOUNTER::default();
    // Paths are static, null-terminated strings. English names work across OS locales.
    (unsafe { PdhAddEnglishCounterW(handle, path, 0, &mut counter) } == 0).then_some(counter)
}

fn read_counter(
    counter: PDH_HCOUNTER,
    format: PDH_FMT,
    buffer: &mut Vec<PDH_FMT_COUNTERVALUE_ITEM_W>,
    mut accept: impl FnMut(&str, &PDH_FMT_COUNTERVALUE),
) {
    // PDH first reports the required byte size. The typed buffer provides alignment for
    // the item array and room for the name strings that follow it.
    let mut bytes = 0;
    let mut count = 0;
    let status =
        unsafe { PdhGetFormattedCounterArrayW(counter, format, &mut bytes, &mut count, None) };
    if status != PDH_MORE_DATA || bytes == 0 || bytes > 16 * 1024 * 1024 {
        return;
    }
    buffer.resize(
        (bytes as usize).div_ceil(size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>()),
        PDH_FMT_COUNTERVALUE_ITEM_W::default(),
    );
    let status = unsafe {
        PdhGetFormattedCounterArrayW(
            counter,
            format,
            &mut bytes,
            &mut count,
            Some(buffer.as_mut_ptr()),
        )
    };
    if status != 0 || count as usize > buffer.len() {
        return;
    }
    for item in &buffer[..count as usize] {
        if matches!(
            item.FmtValue.CStatus,
            PDH_CSTATUS_VALID_DATA | PDH_CSTATUS_NEW_DATA
        ) && !item.szName.is_null()
        {
            // On success PDH provides a terminated name within the buffer.
            if let Ok(name) = unsafe { item.szName.to_string() } {
                accept(&name, &item.FmtValue);
            }
        }
    }
}

fn instance(name: &str) -> Option<(AdapterId, u32, Option<u32>)> {
    let luid = name
        .strip_prefix("luid_")
        .or_else(|| name.split_once("_luid_").map(|(_, parts)| parts))?;
    let mut fields = luid.split('_');
    let high = u32::from_str_radix(fields.next()?.strip_prefix("0x")?, 16).ok()?;
    let low = u32::from_str_radix(fields.next()?.strip_prefix("0x")?, 16).ok()?;
    if fields.next()? != "phys" {
        return None;
    }
    let node = fields.next()?.split('#').next()?.parse().ok()?;
    let engine = match fields.next() {
        Some("eng") => Some(fields.next()?.parse().ok()?),
        None => None,
        _ => return None,
    };
    Some(((high, low), node, engine))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_adapter_luid_and_preserves_physical_engine_identity() {
        assert_eq!(
            instance("pid_42_luid_0xffffffff_0x0000BAAE_phys_1_eng_3_engtype_3D"),
            Some(((u32::MAX, 0xBAAE), 1, Some(3)))
        );
        assert_eq!(
            instance("luid_0xffffffff_0x0000BAAE_phys_1#1"),
            Some(((u32::MAX, 0xBAAE), 1, None))
        );
        assert_eq!(instance("_Total"), None);
        assert_eq!(instance("luid_0x0_bad_phys_0"), None);
    }
}

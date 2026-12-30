//! How much of the memory and of the video memory is in use.
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::LUID;
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE,
};
use windows::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW,
    PdhOpenQueryW, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_LARGE, PDH_HCOUNTER, PDH_HQUERY,
    PDH_MORE_DATA,
};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

/// Bytes of memory in use and in all.
pub fn ram() -> Option<(u64, u64)> {
    let mut status = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    unsafe { GlobalMemoryStatusEx(&mut status) }.ok()?;
    let total = status.ullTotalPhys;
    Some((total.saturating_sub(status.ullAvailPhys), total))
}

/// The video memory of the adapter that has the most of it of its own.
pub struct Video {
    total: u64,
    /// The start of the adapter's name among the performance counters, in lower case.
    instance: String,
    query: PDH_HQUERY,
    used: PDH_HCOUNTER,
}

impl Video {
    pub fn new() -> Result<Video, String> {
        let (total, luid) = largest_adapter()?;
        let instance = format!("luid_0x{:08x}_0x{:08x}_", luid.HighPart, luid.LowPart);
        let mut query = PDH_HQUERY::default();
        let mut used = PDH_HCOUNTER::default();
        unsafe {
            check("query", PdhOpenQueryW(PCWSTR::null(), 0, &mut query))?;
            let path = w!("\\GPU Adapter Memory(*)\\Dedicated Usage");
            if let Err(e) = check("counter", PdhAddEnglishCounterW(query, path, 0, &mut used)) {
                PdhCloseQuery(query);
                return Err(e);
            }
        }
        Ok(Video {
            total,
            instance,
            query,
            used,
        })
    }

    /// Bytes of video memory in use, by all programs, and in all.
    pub fn read(&self) -> Result<(u64, u64), String> {
        unsafe {
            check("collect", PdhCollectQueryData(self.query))?;
            let (mut bytes, mut count) = (0, 0);
            let sized = PdhGetFormattedCounterArrayW(
                self.used,
                PDH_FMT_LARGE,
                &mut bytes,
                &mut count,
                None,
            );
            if sized != PDH_MORE_DATA {
                return Err(format!("sizing the values: {sized:#x}"));
            }
            // In u64 so that the items, which hold pointers and numbers, are aligned.
            let mut buffer = vec![0u64; (bytes as usize).div_ceil(8)];
            let items = buffer.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
            check(
                "values",
                PdhGetFormattedCounterArrayW(
                    self.used,
                    PDH_FMT_LARGE,
                    &mut bytes,
                    &mut count,
                    Some(items),
                ),
            )?;
            let items = std::slice::from_raw_parts(items, count as usize);
            let used: i64 = items
                .iter()
                .filter(|item| {
                    let name = item.szName.to_string().unwrap_or_default();
                    name.to_lowercase().starts_with(&self.instance)
                })
                .map(|item| item.FmtValue.Anonymous.largeValue)
                .sum();
            Ok((used.max(0) as u64, self.total))
        }
    }
}

impl Drop for Video {
    fn drop(&mut self) {
        unsafe {
            PdhCloseQuery(self.query);
        }
    }
}

fn check(what: &str, status: u32) -> Result<(), String> {
    match status {
        0 => Ok(()),
        _ => Err(format!("{what}: {status:#x}")),
    }
}

pub(crate) fn largest_adapter() -> Result<(u64, LUID), String> {
    let step = |e: windows::core::Error| format!("adapters: {e}");
    let factory: IDXGIFactory1 = unsafe { CreateDXGIFactory1() }.map_err(step)?;
    let mut best: Option<(u64, LUID)> = None;
    let mut index = 0;
    while let Ok(adapter) = unsafe { factory.EnumAdapters1(index) } {
        index += 1;
        let Ok(described) = (unsafe { adapter.GetDesc1() }) else {
            continue;
        };
        if described.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
            continue;
        }
        let total = described.DedicatedVideoMemory as u64;
        if total > best.as_ref().map_or(0, |b| b.0) {
            best = Some((total, described.AdapterLuid));
        }
    }
    best.ok_or_else(|| "no adapter has video memory of its own".into())
}

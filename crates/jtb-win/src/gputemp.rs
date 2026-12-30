//! The GPU temperature the display driver reports to Windows, as Task Manager shows it.
use windows::Wdk::Graphics::Direct3D::{
    D3DKMTCloseAdapter, D3DKMTOpenAdapterFromLuid, D3DKMTQueryAdapterInfo, D3DKMT_ADAPTER_PERFDATA,
    D3DKMT_CLOSEADAPTER, D3DKMT_OPENADAPTERFROMLUID, D3DKMT_QUERYADAPTERINFO,
    KMTQAITYPE_ADAPTERPERFDATA,
};

/// Tenths of a degree Celsius of the adapter with the most video memory; 0 when it reports none.
pub fn deci_celsius() -> Result<u32, String> {
    let (_, luid) = crate::memory::largest_adapter()?;
    let mut open = D3DKMT_OPENADAPTERFROMLUID {
        AdapterLuid: luid,
        ..Default::default()
    };
    let status = unsafe { D3DKMTOpenAdapterFromLuid(&mut open) };
    if status.is_err() {
        return Err(format!("open adapter: {:#x}", status.0));
    }
    let mut data = D3DKMT_ADAPTER_PERFDATA::default();
    let mut query = D3DKMT_QUERYADAPTERINFO {
        hAdapter: open.hAdapter,
        Type: KMTQAITYPE_ADAPTERPERFDATA,
        pPrivateDriverData: (&raw mut data).cast(),
        PrivateDriverDataSize: size_of::<D3DKMT_ADAPTER_PERFDATA>() as u32,
    };
    let status = unsafe { D3DKMTQueryAdapterInfo(&mut query) };
    let close = D3DKMT_CLOSEADAPTER {
        hAdapter: open.hAdapter,
    };
    unsafe {
        let _ = D3DKMTCloseAdapter(&close);
    }
    if status.is_err() {
        return Err(format!("query adapter: {:#x}", status.0));
    }
    Ok(data.Temperature)
}

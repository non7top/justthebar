//! One HTTPS GET through WinHTTP, which follows the system's proxy settings.
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpReadData,
    WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetTimeouts,
    WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE,
};

const LIMIT: usize = 64 * 1024;

struct Handle(*mut core::ffi::c_void);

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}

fn handle(raw: *mut core::ffi::c_void) -> Option<Handle> {
    (!raw.is_null()).then(|| Handle(raw))
}

/// The body of `https://host/path`; none on any failure. Blocks for up to a few seconds.
pub fn get(host: &str, path: &str) -> Option<String> {
    unsafe {
        let session = handle(WinHttpOpen(
            &HSTRING::from("PryBar"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ))?;
        WinHttpSetTimeouts(session.0, 5000, 5000, 5000, 5000).ok()?;
        let connection = handle(WinHttpConnect(session.0, &HSTRING::from(host), 443, 0))?;
        let request = handle(WinHttpOpenRequest(
            connection.0,
            &HSTRING::from("GET"),
            &HSTRING::from(path),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        WinHttpSendRequest(request.0, None, None, 0, 0, 0).ok()?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut()).ok()?;
        let mut body = Vec::new();
        let mut chunk = [0u8; 2048];
        while body.len() < LIMIT {
            let mut read = 0;
            let size = chunk.len() as u32;
            WinHttpReadData(request.0, chunk.as_mut_ptr().cast(), size, &mut read).ok()?;
            if read == 0 {
                break;
            }
            body.extend_from_slice(&chunk[..read as usize]);
        }
        String::from_utf8(body).ok()
    }
}

//! The ASUS ACPI driver. Reading a device and selecting a performance mode are all it offers.
use jtb_core::hardware::{self, Mode, ModeDevice};
use windows::core::w;
use windows::Win32::Foundation::{CloseHandle, GENERIC_READ, GENERIC_WRITE, HANDLE};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::IO::DeviceIoControl;

pub struct Driver(HANDLE);

impl Driver {
    /// Fails on a machine without the driver. Shared, as G-Helper holds it open too.
    pub fn open() -> Result<Driver, String> {
        unsafe {
            CreateFileW(
                w!(r"\\.\ATKACPI"),
                (GENERIC_READ | GENERIC_WRITE).0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                None,
            )
        }
        .map(Driver)
        .map_err(|e| e.to_string())
    }

    /// The reply for a device; zeros, which count as absent, when the call fails.
    pub fn read(&self, device: u32) -> [u8; 16] {
        self.call(&hardware::read_request(device))
            .unwrap_or_default()
    }

    pub fn select_mode(&self, device: ModeDevice, mode: Mode) -> Result<(), String> {
        let reply = self.call(&hardware::mode_request(device, mode))?;
        if hardware::accepted(&reply) {
            Ok(())
        } else {
            Err(format!("the driver answered {:02x?}", &reply[..4]))
        }
    }

    fn call(&self, request: &[u8; 16]) -> Result<[u8; 16], String> {
        let mut reply = [0u8; 16];
        let mut written = 0;
        unsafe {
            DeviceIoControl(
                self.0,
                hardware::IOCTL,
                Some(request.as_ptr().cast()),
                request.len() as u32,
                Some(reply.as_mut_ptr().cast()),
                reply.len() as u32,
                Some(&mut written),
                None,
            )
        }
        .map_err(|e| e.to_string())?;
        Ok(reply)
    }
}

impl Drop for Driver {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

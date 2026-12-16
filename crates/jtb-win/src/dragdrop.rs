use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};

use windows::core::{implement, Ref, Result};
use windows::Win32::Foundation::{HWND, POINT, POINTL};
use windows::Win32::System::Com::{
    IDataObject, DVASPECT_CONTENT, FORMATETC, STGMEDIUM, TYMED_HGLOBAL,
};
use windows::Win32::System::Ole::{
    IDropTarget, IDropTarget_Impl, OleInitialize, RegisterDragDrop, ReleaseStgMedium,
    RevokeDragDrop, CF_HDROP, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_NONE,
};
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};

/// What a bar window wants to know about a drag over it. A plain `WM_DROPFILES` says nothing until
/// the drop, so a drag hovering over a button could not be told from one passing by.
#[derive(Clone, Copy)]
pub struct DropEvents {
    /// The drag is at this screen point; called again as it moves.
    pub over: fn(HWND, POINT),
    /// The drag left the window, was cancelled or ended elsewhere.
    pub leave: fn(HWND),
    /// Files were dropped on the window.
    pub dropped: fn(HWND, Vec<String>),
}

#[implement(IDropTarget)]
struct DropTarget {
    // IUnknownImpl requires Send + Sync, which a raw HWND is not.
    hwnd: isize,
    events: DropEvents,
    carries_files: AtomicBool,
}

fn file_format() -> FORMATETC {
    FORMATETC {
        cfFormat: CF_HDROP.0,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
    }
}

fn holds_files(data: &IDataObject) -> bool {
    unsafe { data.QueryGetData(&file_format()) }.is_ok()
}

fn files_of(data: &IDataObject) -> Vec<String> {
    let mut files = Vec::new();
    let Ok(mut medium) = (unsafe { data.GetData(&file_format()) }) else {
        return files;
    };
    let drop = HDROP(unsafe { medium.u.hGlobal }.0);
    let count = unsafe { DragQueryFileW(drop, u32::MAX, None) };
    for index in 0..count {
        let mut buf = [0u16; 1024];
        let len = unsafe { DragQueryFileW(drop, index, Some(&mut buf)) } as usize;
        files.push(String::from_utf16_lossy(&buf[..len.min(buf.len())]));
    }
    unsafe { ReleaseStgMedium(&mut medium as *mut STGMEDIUM) };
    files
}

impl DropTarget {
    fn window(&self) -> HWND {
        HWND(self.hwnd as *mut c_void)
    }

    fn effect(&self, allowed: DROPEFFECT) -> DROPEFFECT {
        if self.carries_files.load(Ordering::Relaxed) && allowed.0 & DROPEFFECT_COPY.0 != 0 {
            DROPEFFECT_COPY
        } else {
            DROPEFFECT_NONE
        }
    }
}

impl IDropTarget_Impl for DropTarget_Impl {
    fn DragEnter(
        &self,
        data: Ref<IDataObject>,
        _keys: MODIFIERKEYS_FLAGS,
        point: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> Result<()> {
        self.carries_files
            .store(data.as_ref().is_some_and(holds_files), Ordering::Relaxed);
        unsafe { *effect = self.effect(*effect) };
        (self.events.over)(
            self.window(),
            POINT {
                x: point.x,
                y: point.y,
            },
        );
        Ok(())
    }

    fn DragOver(
        &self,
        _keys: MODIFIERKEYS_FLAGS,
        point: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> Result<()> {
        unsafe { *effect = self.effect(*effect) };
        (self.events.over)(
            self.window(),
            POINT {
                x: point.x,
                y: point.y,
            },
        );
        Ok(())
    }

    fn DragLeave(&self) -> Result<()> {
        (self.events.leave)(self.window());
        Ok(())
    }

    fn Drop(
        &self,
        data: Ref<IDataObject>,
        _keys: MODIFIERKEYS_FLAGS,
        _point: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> Result<()> {
        let files = data.as_ref().map(files_of).unwrap_or_default();
        unsafe { *effect = self.effect(*effect) };
        (self.events.leave)(self.window());
        if !files.is_empty() {
            (self.events.dropped)(self.window(), files);
        }
        Ok(())
    }
}

/// Makes `hwnd` a drop target for files. The calling thread must pump messages, as OLE delivers
/// the drag calls through them.
pub fn register(hwnd: HWND, events: DropEvents) -> Result<()> {
    unsafe {
        OleInitialize(None)?;
        let target: IDropTarget = DropTarget {
            hwnd: hwnd.0 as isize,
            events,
            carries_files: AtomicBool::new(false),
        }
        .into();
        RegisterDragDrop(hwnd, &target)
    }
}

pub fn revoke(hwnd: HWND) {
    unsafe {
        let _ = RevokeDragDrop(hwnd);
    }
}

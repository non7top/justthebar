use std::ffi::c_void;
use std::ptr::copy_nonoverlapping;
use std::sync::OnceLock;

use jtb_core::state::split_args;
use windows::core::{Interface, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::Graphics::Gdi::{
    CreateBitmap, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject,
    BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP, HDC, HGDIOBJ,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
    STGM_READ,
};
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconIndirect, CreatePopupMenu, DestroyMenu, DrawIconEx, GetCursorPos,
    GetIconInfo, GetSystemMetrics, LoadCursorW, SetCursor, SetForegroundWindow, TrackPopupMenu,
    DI_NORMAL, HCURSOR, HICON, HMENU, ICONINFO, IDC_ARROW, IDC_NO, IDC_SIZEALL, MF_ENABLED,
    MF_GRAYED, MF_POPUP, MF_SEPARATOR, MF_STRING, SM_CXCURSOR, SM_CYCURSOR, TPM_NONOTIFY,
    TPM_RETURNCMD,
};

fn until_nul(buf: &[u16]) -> String {
    let end = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

/// Target program and arguments of a `.lnk` shortcut.
pub fn resolve_shortcut(path: &str) -> Option<(String, Vec<String>)> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let file: IPersistFile = link.cast().ok()?;
        file.Load(&HSTRING::from(path), STGM_READ).ok()?;
        let mut target = [0u16; 1024];
        link.GetPath(&mut target, std::ptr::null_mut(), 0).ok()?;
        let mut args = [0u16; 1024];
        link.GetArguments(&mut args).ok()?;
        let target = until_nul(&target);
        (!target.is_empty()).then(|| (target, split_args(&until_nul(&args))))
    }
}

/// Entry in a hierarchical popup menu.
pub enum MenuItem<'a> {
    Separator,
    Action {
        label: &'a str,
        enabled: bool,
        id: usize,
    },
    Submenu {
        label: &'a str,
        enabled: bool,
        items: Vec<MenuItem<'a>>,
    },
}

/// Shows a context menu at the cursor and returns the index of the chosen entry; a label of `-`
/// is a separator.
pub fn popup_menu(hwnd: HWND, items: &[(&str, bool)]) -> Option<usize> {
    let tree: Vec<MenuItem<'_>> = items
        .iter()
        .enumerate()
        .map(|(id, (label, enabled))| {
            if *label == "-" {
                MenuItem::Separator
            } else {
                MenuItem::Action {
                    label,
                    enabled: *enabled,
                    id,
                }
            }
        })
        .collect();
    popup_menu_tree(hwnd, &tree)
}

/// Shows a context menu with optional nested submenus and returns the `id` of the chosen action.
pub fn popup_menu_tree(hwnd: HWND, items: &[MenuItem<'_>]) -> Option<usize> {
    unsafe {
        let menu = CreatePopupMenu().ok()?;
        populate_menu(menu, items);
        let mut at = POINT::default();
        let _ = GetCursorPos(&mut at);
        let _ = SetForegroundWindow(hwnd);
        let chosen = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY,
            at.x,
            at.y,
            None,
            hwnd,
            None,
        );
        let _ = DestroyMenu(menu);
        let id = chosen.0 as usize;
        (id > 0).then(|| id - 1)
    }
}

unsafe fn populate_menu(menu: HMENU, items: &[MenuItem<'_>]) {
    for item in items {
        match item {
            MenuItem::Separator => {
                let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            }
            MenuItem::Action { label, enabled, id } => {
                let flags = MF_STRING | if *enabled { MF_ENABLED } else { MF_GRAYED };
                let _ = AppendMenuW(menu, flags, id + 1, &HSTRING::from(*label));
            }
            MenuItem::Submenu {
                label,
                enabled,
                items: sub_items,
            } => {
                if let Ok(sub) = CreatePopupMenu() {
                    populate_menu(sub, sub_items);
                    let flags = MF_POPUP | if *enabled { MF_ENABLED } else { MF_GRAYED };
                    if AppendMenuW(menu, flags, sub.0 as usize, &HSTRING::from(*label)).is_err() {
                        let _ = DestroyMenu(sub);
                    }
                }
            }
        }
    }
}

pub fn set_arrow_cursor() {
    set_stock_cursor(IDC_ARROW);
}

pub fn set_move_cursor() {
    set_stock_cursor(IDC_SIZEALL);
}

pub fn set_no_cursor() {
    set_stock_cursor(IDC_NO);
}

/// Sets the arrow cursor with a chain-link badge in its lower-right corner.
pub fn set_link_cursor() {
    static LINK_CURSOR: OnceLock<isize> = OnceLock::new();
    let handle = *LINK_CURSOR.get_or_init(|| build_link_cursor().unwrap_or(0));
    if handle != 0 {
        unsafe {
            SetCursor(Some(HCURSOR(handle as *mut c_void)));
        }
    } else {
        set_arrow_cursor();
    }
}

fn set_stock_cursor(id: PCWSTR) {
    unsafe {
        if let Ok(cursor) = LoadCursorW(None, id) {
            SetCursor(Some(cursor));
        }
    }
}

fn build_link_cursor() -> Option<isize> {
    unsafe {
        let cx = GetSystemMetrics(SM_CXCURSOR).max(32) as u32;
        let cy = GetSystemMetrics(SM_CYCURSOR).max(32) as u32;
        let arrow = LoadCursorW(None, IDC_ARROW).ok()?;
        let mut info = ICONINFO::default();
        let (hx, hy) = if GetIconInfo(HICON(arrow.0), &mut info).is_ok() {
            if !info.hbmColor.is_invalid() {
                let _ = DeleteObject(HGDIOBJ(info.hbmColor.0));
            }
            if !info.hbmMask.is_invalid() {
                let _ = DeleteObject(HGDIOBJ(info.hbmMask.0));
            }
            (info.xHotspot, info.yHotspot)
        } else {
            (0, 0)
        };

        let mut pixels = capture_cursor_bgra(HICON(arrow.0), cx, cy)?;
        stamp_link_badge(&mut pixels, cx, cy);

        let dc = CreateCompatibleDC(None);
        let (color_bmp, color_bits) = create_argb_dib(dc, cx, cy)?;
        copy_nonoverlapping(pixels.as_ptr(), color_bits, pixels.len());
        let _ = DeleteDC(dc);

        let mask_bmp = CreateBitmap(cx as i32, cy as i32, 1, 1, None);
        if mask_bmp.is_invalid() {
            let _ = DeleteObject(HGDIOBJ(color_bmp.0));
            return None;
        }
        let icon_info = ICONINFO {
            fIcon: false.into(),
            xHotspot: hx,
            yHotspot: hy,
            hbmMask: mask_bmp,
            hbmColor: color_bmp,
        };
        let created = CreateIconIndirect(&icon_info).ok();
        let _ = DeleteObject(HGDIOBJ(color_bmp.0));
        let _ = DeleteObject(HGDIOBJ(mask_bmp.0));
        created.map(|h| h.0 as isize)
    }
}

/// Draws `icon` over black and white backgrounds to recover true per-pixel alpha for any cursor.
unsafe fn capture_cursor_bgra(icon: HICON, cx: u32, cy: u32) -> Option<Vec<u8>> {
    let dc = CreateCompatibleDC(None);
    let len = (cx * cy * 4) as usize;
    let Some((bmp_black, ptr_black)) = create_argb_dib(dc, cx, cy) else {
        let _ = DeleteDC(dc);
        return None;
    };
    let Some((bmp_white, ptr_white)) = create_argb_dib(dc, cx, cy) else {
        let _ = DeleteObject(HGDIOBJ(bmp_black.0));
        let _ = DeleteDC(dc);
        return None;
    };

    let black_slice = std::slice::from_raw_parts_mut(ptr_black, len);
    let white_slice = std::slice::from_raw_parts_mut(ptr_white, len);
    for px in black_slice.as_chunks_mut::<4>().0 {
        *px = [0, 0, 0, 255];
    }
    for px in white_slice.as_chunks_mut::<4>().0 {
        *px = [255, 255, 255, 255];
    }

    let old = SelectObject(dc, HGDIOBJ(bmp_black.0));
    let _ = DrawIconEx(dc, 0, 0, icon, cx as i32, cy as i32, 0, None, DI_NORMAL);
    SelectObject(dc, HGDIOBJ(bmp_white.0));
    let _ = DrawIconEx(dc, 0, 0, icon, cx as i32, cy as i32, 0, None, DI_NORMAL);
    SelectObject(dc, old);

    let mut out = vec![0u8; len];
    for i in 0..(cx * cy) as usize {
        let off = i * 4;
        let dr = white_slice[off + 2] as i32 - black_slice[off + 2] as i32;
        let alpha = (255 - dr).clamp(0, 255) as u8;
        if alpha > 0 {
            out[off] = black_slice[off].min(alpha);
            out[off + 1] = black_slice[off + 1].min(alpha);
            out[off + 2] = black_slice[off + 2].min(alpha);
            out[off + 3] = alpha;
        }
    }

    let _ = DeleteObject(HGDIOBJ(bmp_black.0));
    let _ = DeleteObject(HGDIOBJ(bmp_white.0));
    let _ = DeleteDC(dc);
    Some(out)
}

unsafe fn create_argb_dib(dc: HDC, width: u32, height: u32) -> Option<(HBITMAP, *mut u8)> {
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width as i32,
            biHeight: -(height as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits: *mut c_void = std::ptr::null_mut();
    let bmp = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
    if bits.is_null() {
        let _ = DeleteObject(HGDIOBJ(bmp.0));
        return None;
    }
    Some((bmp, bits as *mut u8))
}

fn stamp_link_badge(bgra: &mut [u8], cx: u32, cy: u32) {
    const GLYPH: [&[u8]; 13] = [
        b".......######.",
        b"......#WWWWWW#",
        b".....#WW####W#",
        b".....#W#..#WW#",
        b"....###W###WW#",
        b"...#WW###WW##.",
        b"..#WW#.#WW#...",
        b"..#WW###WW#...",
        b".##WW###W###..",
        b".#WW#..#W#....",
        b".#W####WW#....",
        b".#WWWWWW#.....",
        b"..######......",
    ];
    let gw = GLYPH[0].len() as u32;
    let gh = GLYPH.len() as u32;
    let scale = (cx / 32).max(1);
    let bw = gw * scale;
    let bh = gh * scale;
    let ox = cx.saturating_sub(bw + scale);
    let oy = cy.saturating_sub(bh + scale);
    for (gy, row) in GLYPH.iter().enumerate() {
        for (gx, ch) in row.iter().enumerate() {
            let color = match ch {
                b'#' => [28, 22, 18, 255],
                b'W' => [255, 244, 224, 255],
                _ => continue,
            };
            for sy in 0..scale {
                for sx in 0..scale {
                    let x = ox + gx as u32 * scale + sx;
                    let y = oy + gy as u32 * scale + sy;
                    if x < cx && y < cy {
                        let off = ((y * cx + x) * 4) as usize;
                        bgra[off..off + 4].copy_from_slice(&color);
                    }
                }
            }
        }
    }
}

/// The system's window for choosing a file that exists; none when it is cancelled.
pub fn pick_file(owner: windows::Win32::Foundation::HWND) -> Option<String> {
    use windows::core::{w, PWSTR};
    use windows::Win32::UI::Controls::Dialogs::{
        GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_HIDEREADONLY, OFN_NOCHANGEDIR, OPENFILENAMEW,
    };
    let mut path = [0u16; 512];
    let mut options = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFilter: w!("Text files\0*.txt\0All files\0*.*\0"),
        lpstrFile: PWSTR(path.as_mut_ptr()),
        nMaxFile: path.len() as u32,
        Flags: OFN_FILEMUSTEXIST | OFN_HIDEREADONLY | OFN_NOCHANGEDIR,
        ..Default::default()
    };
    if !unsafe { GetOpenFileNameW(&mut options) }.as_bool() {
        return None;
    }
    let length = path.iter().position(|&c| c == 0).unwrap_or(path.len());
    Some(String::from_utf16_lossy(&path[..length]))
}

//! Acrylic behind the bars of a folder window. DWM shows its blur through the parts of the window that the frame is
//! extended into, wherever a pixel's alpha says so. The file list lies outside those parts and stays solid.
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Dwm::{DwmExtendFrameIntoClientArea, DwmSetWindowAttribute};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::Controls::MARGINS;
use windows_sys::Win32::UI::WindowsAndMessaging::{GetPropW, RemovePropW, SetPropW};

/// How much of a background colour stays over the blur, of 255.
const KEPT: u32 = 176;
const MARK: [u16; 12] = [b'S' as u16, b'm' as u16, b'o' as u16, b'o' as u16, b't' as u16, b'h' as u16, b'F' as u16, b'r' as u16, b'o' as u16, b's' as u16, b't' as u16, 0];

/// Whether the top-level window `h` has glass now.
pub fn on(h: HWND) -> bool { unsafe { !GetPropW(h, MARK.as_ptr()).is_null() } }

/// Gives `h` glass on its left, top and bottom, this many pixels deep. Does nothing unless that was chosen,
/// or before Windows 11 22H2, which has no such backdrop.
pub fn frame(h: HWND, left: i32, top: i32, bottom: i32) {
    let wanted = crate::home::look().is_some_and(|l| l.clear);
    if !wanted && !on(h) { return; }
    unsafe {
        let kind: i32 = if wanted { 3 } else { 1 }; // acrylic, or none
        let done = DwmSetWindowAttribute(h, 38, &kind as *const _ as _, 4) >= 0;
        let glass = wanted && done;
        let m = if glass { MARGINS { cxLeftWidth: left, cxRightWidth: 0, cyTopHeight: top, cyBottomHeight: bottom } } else { std::mem::zeroed() };
        DwmExtendFrameIntoClientArea(h, &m);
        if glass { SetPropW(h, MARK.as_ptr(), 1 as _); } else { RemovePropW(h, MARK.as_ptr()); }
    }
}

const KEPT_MARK: [u16; 11] = [b'S' as u16, b'm' as u16, b'o' as u16, b'o' as u16, b't' as u16, b'h' as u16, b'K' as u16, b'e' as u16, b'p' as u16, b't' as u16, 0];

/// How much of its background colours `h` keeps over the blur, of 255.
pub fn kept(h: HWND) -> u32 {
    match unsafe { GetPropW(h, KEPT_MARK.as_ptr()) } as usize {
        0 => KEPT,
        n => n.min(255) as u32,
    }
}

/// A window that is read for long wants less of what is behind it.
pub fn set_kept(h: HWND, kept: u8) {
    unsafe { SetPropW(h, KEPT_MARK.as_ptr(), usize::from(kept) as _) };
}

/// Lets what is behind through where pixels have one of the `through` colours (COLORREF), as premultiplied BGRA. The further a
/// pixel is from them, the more solid it is: text has no fringes that way, and what is marked lies on the glass as a tint.
/// GDI leaves alpha at zero, so every pixel has to be set.
pub fn alpha(pixels: &mut [u32], through: &[u32], kept: u32) {
    /// Colours this far apart have nothing to do with each other.
    const FAR: u32 = 96;
    let bgra = |c: u32| (c & 0xFF) << 16 | (c & 0xFF00) | (c >> 16 & 0xFF);
    let part = |c: u32, s: u32| c >> s & 0xFF;
    let apart = |a: u32, b: u32| [16, 8, 0].into_iter().map(|s| part(a, s).abs_diff(part(b, s))).max().unwrap_or(0);
    let one = |rgb: u32| {
        let (near, far) = through.iter().map(|&c| (bgra(c), apart(bgra(c), rgb))).min_by_key(|c| c.1).unwrap_or((0, FAR));
        // how much is missing for a solid pixel, of 255
        let open = (255 - kept.min(255)) * FAR.saturating_sub(far) / FAR;
        let a = 255 - open;
        let mixed = |s: u32| part(rgb, s).saturating_sub(part(near, s) * open / 255).min(a) << s;
        a << 24 | mixed(16) | mixed(8) | mixed(0)
    };
    // whole areas have one colour
    let mut last = (0, one(0));
    for p in pixels {
        let rgb = *p & 0x00FF_FFFF;
        if rgb != last.0 { last = (rgb, one(rgb)); }
        *p = last.1;
    }
}

/// `alpha` for what is already drawn in `r` of `dc`.
///
/// # Safety
/// `dc` is a valid DC.
pub unsafe fn retouch(dc: HDC, r: RECT, through: &[u32]) {
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    if w <= 0 || h <= 0 { return; }
    unsafe {
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
        let mut bits = null_mut();
        let mem = CreateCompatibleDC(dc);
        let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if !bmp.is_null() {
            let old = SelectObject(mem, bmp as HGDIOBJ);
            BitBlt(mem, 0, 0, w, h, dc, r.left, r.top, SRCCOPY);
            GdiFlush();
            alpha(std::slice::from_raw_parts_mut(bits as *mut u32, (w * h) as usize), through, KEPT);
            BitBlt(dc, r.left, r.top, w, h, mem, 0, 0, SRCCOPY);
            SelectObject(mem, old);
            DeleteObject(bmp as HGDIOBJ);
        }
        DeleteDC(mem);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_ground_is_see_through_and_text_is_not() {
        let ground = 0x0030_2010; // as COLORREF
        let mut p = [0x0010_2030, 0x00FF_FFFF, 0x0018_2838, 0x0000_0000];
        alpha(&mut p, &[ground], 176);
        assert_eq!(p[0] >> 24, 176);
        assert_eq!(p[1], 0xFFFF_FFFF);
        let tint = p[2] >> 24;
        assert!(tint > 176 && tint < 255, "a tint lies on the glass: {tint}");
        // premultiplied: no channel is above the alpha
        for v in p { assert!([16, 8, 0].iter().all(|s| (v >> s & 255) <= v >> 24), "{v:x}"); }
    }
    #[test]
    fn white_ground_does_not_overflow() {
        let mut p = [0x00FA_FAFC, 0x00FF_FFFF, 0x0016_161A];
        alpha(&mut p, &[0x00FC_FAFA], 176);
        for v in p { assert!([16, 8, 0].iter().all(|s| (v >> s & 255) <= v >> 24), "{v:x}"); }
        assert_eq!(p[2], 0xFF16_161A);
    }
}

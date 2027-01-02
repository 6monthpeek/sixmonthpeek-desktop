//! Acrylic behind the bars of a folder window. DWM shows its blur through the parts of the window that the frame is
//! extended into, wherever a pixel's alpha says so. The file list lies outside those parts and stays solid.
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
use windows_sys::Win32::Graphics::Dwm::{DwmExtendFrameIntoClientArea, DwmSetWindowAttribute};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::Controls::MARGINS;
use windows_sys::Win32::UI::WindowsAndMessaging::{GA_ROOT, GetAncestor, GetClientRect, GetPropW, RemovePropW, SetPropW};

/// How much of a background colour stays over the blur, of 255.
const KEPT: u32 = 176;
const MARK: [u16; 12] = [b'S' as u16, b'm' as u16, b'o' as u16, b'o' as u16, b't' as u16, b'h' as u16, b'F' as u16, b'r' as u16, b'o' as u16, b's' as u16, b't' as u16, 0];

/// How deep the glass is at the left, the top and the bottom of the window, each and one more, so that none is not nothing.
const ZONE: [[u16; 9]; 3] = [wide(*b"SmoothGl\0"), wide(*b"SmoothGt\0"), wide(*b"SmoothGb\0")];
const fn wide(b: [u8; 9]) -> [u16; 9] {
    let (mut w, mut i) = ([0u16; 9], 0);
    while i < 9 { w[i] = b[i] as u16; i += 1; }
    w
}

/// Glass belongs to a window of its own. What lies in it, also of another process, shows that one's.
fn root(h: HWND) -> HWND { unsafe { GetAncestor(h, GA_ROOT) } }

/// Whether the window of `h` has glass now.
pub fn on(h: HWND) -> bool { unsafe { !GetPropW(root(h), MARK.as_ptr()).is_null() } }

/// Gives `h` glass on its left, top and bottom, this many pixels deep. Does nothing unless that was chosen, for a window
/// inside of another, or before Windows 11 22H2, which has no such backdrop.
pub fn frame(h: HWND, left: i32, top: i32, bottom: i32) {
    let (wanted, was) = (crate::home::look().is_some_and(|l| l.clear), on(h));
    if !wanted && !was || root(h) != h { return; }
    unsafe {
        let kind: i32 = if wanted { 3 } else { 1 }; // acrylic, or none
        let done = DwmSetWindowAttribute(h, 38, &kind as *const _ as _, 4) >= 0;
        let glass = wanted && done;
        let m = if glass { MARGINS { cxLeftWidth: left, cxRightWidth: 0, cyTopHeight: top, cyBottomHeight: bottom } } else { std::mem::zeroed() };
        DwmExtendFrameIntoClientArea(h, &m);
        let before = zone(h);
        for (name, v) in ZONE.iter().zip([left, top, bottom]) {
            if glass { SetPropW(h, name.as_ptr(), (v.max(0) as usize + 1) as _); } else { RemovePropW(h, name.as_ptr()); }
        }
        if glass { SetPropW(h, MARK.as_ptr(), 1 as _); } else { RemovePropW(h, MARK.as_ptr()); }
        // What is painted for other edges, in the half beside this folder, too.
        let now = zone(h);
        if glass != was || (before.1, before.2) != (now.1, now.2) { RedrawWindow(h, null(), null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN); }
    }
}
fn zone(h: HWND) -> (i32, i32, i32) {
    let of = |n: usize| (unsafe { GetPropW(h, ZONE[n].as_ptr()) } as usize as i32 - 1).max(0);
    (of(0), of(1), of(2))
}
/// How many pixels of a row are on the glass, from its left. `x`, `y`: where the row is in a window `tall` high.
fn lit(x: i32, y: i32, w: i32, tall: i32, (left, top, bottom): (i32, i32, i32)) -> i32 {
    if y < top || y >= tall - bottom { w } else { (left - x).clamp(0, w) }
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

/// `alpha` for what is already drawn in `r` of `dc`, in the place of that part of `h`. Only where its window has glass.
///
/// # Safety
/// `dc` is a valid DC.
pub unsafe fn retouch(h: HWND, dc: HDC, r: RECT, through: &[u32]) {
    let (w, tall) = (r.right - r.left, r.bottom - r.top);
    if w <= 0 || tall <= 0 { return; }
    unsafe {
        let (window, mut at, mut all) = (root(h), POINT { x: r.left, y: r.top }, std::mem::zeroed::<RECT>());
        MapWindowPoints(h, window, &mut at, 1);
        GetClientRect(window, &mut all);
        let zone = zone(window);
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -tall, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
        let mut bits = null_mut();
        let mem = CreateCompatibleDC(dc);
        let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if !bmp.is_null() {
            let old = SelectObject(mem, bmp as HGDIOBJ);
            BitBlt(mem, 0, 0, w, tall, dc, r.left, r.top, SRCCOPY);
            GdiFlush();
            let all_pixels = std::slice::from_raw_parts_mut(bits as *mut u32, (w * tall) as usize);
            for (row, y) in all_pixels.chunks_exact_mut(w as usize).zip(at.y..) {
                let n = lit(at.x, y, w, all.bottom, zone) as usize;
                if n > 0 { alpha(&mut row[..n], through, KEPT); }
            }
            BitBlt(dc, r.left, r.top, w, tall, mem, 0, 0, SRCCOPY);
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
    fn glass_is_only_at_the_edges_of_the_whole_window() {
        let zone = (230, 120, 26); // left, top, bottom of a window 700 high
        assert_eq!((lit(0, 50, 1000, 700, zone), lit(0, 690, 1000, 700, zone)), (1000, 1000));
        assert_eq!((lit(0, 300, 1000, 700, zone), lit(0, 300, 200, 700, zone)), (230, 200));
        // The folder on the right: its own pane is in the middle of the window and stays solid, its bars do not.
        assert_eq!((lit(600, 300, 230, 700, zone), lit(600, 119, 400, 700, zone), lit(600, 120, 400, 700, zone)), (0, 400, 0));
        assert_eq!(ZONE[1], [83, 109, 111, 111, 116, 104, 71, 116, 0]);
    }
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

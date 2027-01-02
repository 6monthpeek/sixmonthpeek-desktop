//! Drawing: the tabs and the grid of characters, into one picture that is copied to the window at once.
use crate::moves::What;
use crate::{App, Hot};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::Graphics::GdiPlus::*;
use winrust_common::style::{mix, pal, rgb, style};

/// The sixteen colours programs name, on dark and on light ground.
const DARK: [u32; 16] = [0x2e2e36, 0xf7768e, 0x6fd58a, 0xe6c06a, 0x7aa2f7, 0xbb9af7, 0x62cfe0, 0xc8c8d2, 0x6b6b7a, 0xff94a6, 0x8ef0a6, 0xffd98a, 0x9dbcff, 0xd2b8ff, 0x8ce8f5, 0xffffff];
const LIGHT: [u32; 16] = [0x1f1f24, 0xc4264a, 0x1c7c3c, 0x8a6200, 0x2458c4, 0x7b3fc0, 0x0b7285, 0x6b6b73, 0x55555e, 0xd83a5e, 0x23914a, 0xa37400, 0x2f6ae0, 0x8e50d8, 0x0f869c, 0x2a2a30];

/// `0xRRGGBB` as GDI wants it.
fn hex(c: u32) -> u32 {
    rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

pub fn color(c: vt100::Color, default: u32, bold: bool, light: bool) -> u32 {
    let named = if light { &LIGHT } else { &DARK };
    match c {
        vt100::Color::Default => default,
        vt100::Color::Rgb(r, g, b) => rgb(r, g, b),
        vt100::Color::Idx(i) if i < 16 => hex(named[usize::from(if bold && i < 8 { i + 8 } else { i })]),
        vt100::Color::Idx(i) if i < 232 => {
            let step = |n: u8| if n == 0 { 0 } else { 55 + n * 40 };
            let i = i - 16;
            rgb(step(i / 36), step(i / 6 % 6), step(i % 6))
        }
        vt100::Color::Idx(i) => {
            let v = 8 + (i - 232) * 10;
            rgb(v, v, v)
        }
    }
}

/// What the terminal is written on: the dark theme's ground, taken further towards black.
pub fn ground() -> u32 {
    let p = pal();
    if style().light() { p.bg } else { mix(p.bg, 0, 0.45) }
}

unsafe fn fill(dc: HDC, r: RECT, c: u32) {
    unsafe {
        SetBkColor(dc, c);
        ExtTextOutW(dc, 0, 0, ETO_OPAQUE, &r, null(), 0, null());
    }
}

/// A smooth rounded rectangle.
unsafe fn round(dc: HDC, r: RECT, c: u32, radius: i32) {
    unsafe {
        let mut g: *mut GpGraphics = null_mut();
        if GdipCreateFromHDC(dc, &mut g) != 0 || g.is_null() {
            return fill(dc, r, c);
        }
        GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
        let mut path: *mut GpPath = null_mut();
        GdipCreatePath(FillModeAlternate, &mut path);
        let d = (radius * 2).min(r.right - r.left).min(r.bottom - r.top) as f32;
        let (x, y, w, h) = (r.left as f32, r.top as f32, (r.right - r.left) as f32, (r.bottom - r.top) as f32);
        GdipAddPathArc(path, x, y, d, d, 180.0, 90.0);
        GdipAddPathArc(path, x + w - d, y, d, d, 270.0, 90.0);
        GdipAddPathArc(path, x + w - d, y + h - d, d, d, 0.0, 90.0);
        GdipAddPathArc(path, x, y + h - d, d, d, 90.0, 90.0);
        GdipClosePathFigure(path);
        let mut brush: *mut GpSolidFill = null_mut();
        let argb = 0xFF00_0000 | (c & 0xFF) << 16 | (c & 0xFF00) | (c >> 16 & 0xFF);
        GdipCreateSolidFill(argb, &mut brush);
        GdipFillPath(g, brush as *mut GpBrush, path);
        GdipDeleteBrush(brush as *mut GpBrush);
        GdipDeletePath(path);
        GdipDeleteGraphics(g);
    }
}

unsafe fn label(dc: HDC, s: &str, mut r: RECT, font: HFONT, c: u32, how: u32) {
    unsafe {
        let text: Vec<u16> = s.encode_utf16().collect();
        SelectObject(dc, font);
        SetTextColor(dc, c);
        SetBkMode(dc, TRANSPARENT as i32);
        DrawTextW(dc, text.as_ptr(), text.len() as i32, &mut r, how | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS);
    }
}

/// Lines through `points`, with round ends, around the middle of `r`. Signs drawn like this are in the middle to the pixel, which
/// those of a font are not.
unsafe fn strokes(dc: HDC, r: RECT, scale: f32, points: &[[(f32, f32); 2]], c: u32) {
    unsafe {
        let mut g: *mut GpGraphics = null_mut();
        if GdipCreateFromHDC(dc, &mut g) != 0 || g.is_null() {
            return;
        }
        GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
        GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);
        let argb = 0xFF00_0000 | (c & 0xFF) << 16 | (c & 0xFF00) | (c >> 16 & 0xFF);
        let mut pen: *mut GpPen = null_mut();
        GdipCreatePen1(argb, 1.25 * scale, UnitPixel, &mut pen);
        GdipSetPenStartCap(pen, LineCapRound);
        GdipSetPenEndCap(pen, LineCapRound);
        let (x, y) = ((r.left + r.right) as f32 / 2.0, (r.top + r.bottom) as f32 / 2.0);
        for [a, b] in points {
            GdipDrawLine(g, pen, x + a.0 * scale, y + a.1 * scale, x + b.0 * scale, y + b.1 * scale);
        }
        GdipDeletePen(pen);
        GdipDeleteGraphics(g);
    }
}
const CROSS: [[(f32, f32); 2]; 2] = [[(-3.5, -3.5), (3.5, 3.5)], [(-3.5, 3.5), (3.5, -3.5)]];
const PLUS: [[(f32, f32); 2]; 2] = [[(-5.0, 0.0), (5.0, 0.0)], [(0.0, -5.0), (0.0, 5.0)]];

/// Everything below the title bar; `dc` has its origin there. Says whether something is still moving.
pub unsafe fn draw(app: &mut App, h: HWND, dc: HDC, width: i32, height: i32) -> bool {
    unsafe {
        let ground = ground();
        fill(dc, RECT { left: 0, top: 0, right: width, bottom: height }, ground);
        app.moves.busy = false;
        tabs(app, dc, width, ground);
        grid(app, h, dc, width, height, ground);
        menu(app, dc, width, ground);
        app.moves.busy
    }
}

unsafe fn tabs(app: &mut App, dc: HDC, width: i32, ground: u32) {
    unsafe {
        let (p, scale, l) = (pal(), app.dpi as f32 / 96.0, app.layout(width));
        let mut end = app.px(12) as f32;
        for (i, r) in l.tabs.iter().enumerate() {
            let id = app.tabs[i].id;
            let hot = app.hot == Hot::Tab(i) || app.hot == Hot::Close(i);
            // A new one grows out of the one before it.
            let wide = (r.right - r.left) as f32;
            let first = if app.tabs.len() == 1 { wide } else { wide * 0.35 };
            let (x, w) = (app.moves.to(What::X(id), r.left as f32, r.left as f32), app.moves.to(What::W(id), first, wide));
            let on = app.moves.to(What::On(id), if app.tabs.len() == 1 { 1.0 } else { 0.0 }, (i == app.active) as u8 as f32);
            let lit = app.moves.to(What::Hot(id), 0.0, hot as u8 as f32);
            let cross = app.moves.to(What::Cross(id), 0.0, (app.hot == Hot::Close(i)) as u8 as f32);
            let r = RECT { left: x.round() as i32, right: (x + w).round() as i32, ..*r };
            let back = mix(mix(ground, p.hover, lit), p.active, on);
            if on > 0.01 || lit > 0.01 {
                round(dc, r, back, app.px(12));
            }
            let close = RECT { left: r.right - app.px(30), right: r.right - app.px(8), ..l.closes[i] };
            let text = RECT { left: r.left + app.px(14), right: close.left - app.px(4), ..r };
            if text.right > text.left {
                label(dc, app.tabs[i].name, text, app.ui_font, mix(p.dim, p.text, on.max(lit)), DT_LEFT);
            }
            if cross > 0.01 {
                round(dc, close, mix(back, p.text, 0.15 * cross), app.px(8));
            }
            strokes(dc, close, scale, &CROSS, mix(mix(ground, p.dim, 0.75), p.text, cross.max(0.6 * on)));
            end = end.max(x + w + app.px(6) as f32);
        }
        let x = app.moves.to(What::Buttons, l.add.left as f32, l.add.left as f32).max(end.min(l.add.left as f32));
        let shift = x.round() as i32 - l.add.left;
        for (r, what, hot) in [(l.add, What::Add, Hot::Add), (l.choose, What::Choose, Hot::Choose)] {
            // Square, so that the sign has as much room on every side.
            let side = app.px(30);
            let (cx, cy) = ((r.left + r.right) / 2 + shift, (r.top + r.bottom) / 2);
            let r = RECT { left: cx - side / 2, top: cy - side / 2, right: cx - side / 2 + side, bottom: cy - side / 2 + side };
            let lit = app.moves.to(what, 0.0, (app.hot == hot || hot == Hot::Choose && app.menu.is_some()) as u8 as f32);
            if lit > 0.01 {
                round(dc, r, mix(ground, p.hover, lit), app.px(10));
            }
            let ink = mix(mix(ground, p.text, 0.75), p.text, lit);
            if what == What::Add {
                strokes(dc, r, scale, &PLUS, ink);
            } else {
                // It turns over while the list is open.
                let y = 2.0 - 4.0 * app.moves.to(What::Menu, 0.0, app.menu.is_some() as u8 as f32).clamp(0.0, 1.0);
                strokes(dc, r, scale, &[[(-4.0, -y), (0.0, y)], [(0.0, y), (4.0, -y)]], ink);
            }
        }
    }
}

/// One row of the grid at `y`.
unsafe fn line(app: &App, dc: HDC, row: u16, y: i32, ground: u32) {
    unsafe {
        let (p, light) = (pal(), style().light());
        let Some(tab) = app.tabs.get(app.active) else { return };
        let screen = tab.parser.screen();
        let cols = screen.size().1;
        let ox = app.origin().0;
        let (cw, ch) = (app.cell.0, app.cell.1);
        let mut col = 0;
        while col < cols {
            let look = |c: u16| {
                let cell = screen.cell(row, c)?;
                let mut fg = color(cell.fgcolor(), p.text, cell.bold(), light);
                let mut bg = color(cell.bgcolor(), ground, false, light);
                if cell.inverse() {
                    std::mem::swap(&mut fg, &mut bg);
                }
                if cell.dim() {
                    fg = mix(fg, ground, 0.4);
                }
                if app.selected(row, c) {
                    bg = p.active;
                }
                Some((fg, bg, cell.bold(), cell.underline()))
            };
            let Some(now) = look(col) else { break };
            let start = col;
            // cells that look alike are written at once, each character on its own place in the grid
            let (mut text, mut steps, mut blank): (Vec<u16>, Vec<i32>, bool) = (vec![], vec![], true);
            while col < cols && look(col) == Some(now) {
                let Some(cell) = screen.cell(row, col) else { break };
                if !cell.is_wide_continuation() {
                    let s = if cell.has_contents() { cell.contents() } else { " " };
                    blank &= s == " ";
                    let wide = if cell.is_wide() { 2 * cw } else { cw };
                    for (n, unit) in s.encode_utf16().enumerate() {
                        text.push(unit);
                        steps.push(if n == 0 { wide } else { 0 });
                    }
                }
                col += 1;
            }
            let (fg, bg, bold, underline) = now;
            let r = RECT { left: ox + i32::from(start) * cw, top: y, right: ox + i32::from(col) * cw, bottom: y + ch };
            if bg != ground {
                fill(dc, r, bg);
            }
            // Most of a screen is empty.
            if !blank {
                SelectObject(dc, if bold { app.bold_font } else { app.font });
                SetTextColor(dc, fg);
                SetBkMode(dc, TRANSPARENT as i32);
                ExtTextOutW(dc, r.left, y, 0, null(), text.as_ptr(), text.len() as u32, steps.as_ptr());
            }
            if underline {
                fill(dc, RECT { top: r.bottom - app.px(1).max(1), ..r }, fg);
            }
        }
    }
}

unsafe fn grid(app: &mut App, h: HWND, dc: HDC, width: i32, height: i32, ground: u32) {
    unsafe {
        let (ox, oy) = app.origin();
        let (cw, ch) = (app.cell.0, app.cell.1);
        let to = app.back as f32;
        let at = app.moves.to(What::Lines, to, to).max(0.0);
        let Some(tab) = app.tabs.get_mut(app.active) else { return };
        // Between two lines: the upper one is the first of the grid, moved up a little, and one more comes in from below.
        let upper = at.ceil() as usize;
        tab.parser.screen_mut().set_scrollback(upper);
        let moved = ((upper as f32 - at) * ch as f32).round() as i32;
        let (rows, _) = tab.parser.screen().size();
        let bottom = (oy + i32::from(rows) * ch).min(height);
        let saved = SaveDC(dc);
        IntersectClipRect(dc, 0, oy, width, bottom);
        for row in 0..rows {
            line(app, dc, row, oy + i32::from(row) * ch - moved, ground);
        }
        if moved > 0 {
            app.tabs[app.active].parser.screen_mut().set_scrollback(upper - 1);
            line(app, dc, rows - 1, oy + i32::from(rows) * ch - moved, ground);
        }
        RestoreDC(dc, saved);
        let back = app.back;
        let screen = app.tabs[app.active].parser.screen_mut();
        screen.set_scrollback(back);
        if !screen.hide_cursor() && back == 0 && moved == 0 {
            let (row, col) = screen.cursor_position();
            let (tx, ty) = ((ox + i32::from(col) * cw) as f32, (oy + i32::from(row) * ch) as f32);
            // It glides along with what is typed. To another place far away it jumps, as when the screen is cleared.
            if app.caret.is_none_or(|(r, c)| r.abs_diff(row) > 1 || c.abs_diff(col) > 12) {
                app.moves.set(What::CaretX, tx);
                app.moves.set(What::CaretY, ty);
            }
            app.caret = Some((row, col));
            let (x, y) = (app.moves.to(What::CaretX, tx, tx).round() as i32, app.moves.to(What::CaretY, ty, ty).round() as i32);
            let focused = windows_sys::Win32::UI::Input::KeyboardAndMouse::GetFocus() == h;
            let thick = app.px(2).max(2);
            let c = pal().accent;
            if focused {
                round(dc, RECT { left: x, top: y + app.px(1), right: x + thick, bottom: y + ch - app.px(1) }, c, 1);
            } else {
                fill(dc, RECT { left: x, top: y + ch - thick, right: x + cw, bottom: y + ch }, c);
            }
        }
    }
}

/// The list of shells, over everything, shaped like the menus of the bar. It opens downwards, and goes the same way back.
unsafe fn menu(app: &mut App, dc: HDC, width: i32, ground: u32) {
    let t = app.moves.to(What::Menu, 0.0, app.menu.is_some() as u8 as f32).clamp(0.0, 1.0);
    if t < 0.01 {
        return;
    }
    if let Some(i) = app.menu {
        app.marked = i;
    }
    let (panel, rows) = app.menu_rects(width);
    let Some(row) = rows.get(app.marked).copied() else { return };
    let top = if app.menu.is_some() && t < 0.05 { app.moves.set(What::Mark, row.top as f32); row.top as f32 } else { app.moves.to(What::Mark, row.top as f32, row.top as f32) };
    unsafe {
        let p = pal();
        let scale = app.dpi as f32 / 96.0;
        let high = ((panel.bottom - panel.top) as f32 * (0.35 + 0.65 * t)).round() as i32;
        let panel = RECT { bottom: panel.top + high, ..panel };
        let inner = RECT { left: panel.left + 1, top: panel.top + 1, right: panel.right - 1, bottom: panel.bottom - 1 };
        let back = mix(ground, p.text, 0.07 * t);
        round(dc, panel, mix(ground, p.text, 0.16 * t), app.px(16));
        round(dc, inner, back, app.px(16) - 1);
        let saved = SaveDC(dc);
        IntersectClipRect(dc, inner.left, inner.top, inner.right, inner.bottom);
        let y = top.round() as i32;
        round(dc, RECT { top: y, bottom: y + row.bottom - row.top, ..row }, mix(back, p.active, t), app.px(11));
        for (r, shell) in rows.iter().zip(&app.shells) {
            let glyph = RECT { left: r.left + app.px(8), right: r.left + app.px(32), ..*r };
            strokes(dc, glyph, scale, &[[(-5.0, -4.0), (-1.0, 0.0)], [(-1.0, 0.0), (-5.0, 4.0)], [(1.0, 4.5), (6.0, 4.5)]], mix(back, p.dim, t));
            label(dc, shell.name, RECT { left: glyph.right + app.px(10), ..*r }, app.ui_font, mix(back, p.text, t), DT_LEFT);
        }
        RestoreDC(dc, saved);
    }
}

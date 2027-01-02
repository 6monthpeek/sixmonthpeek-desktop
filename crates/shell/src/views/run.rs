//! Run, in place of the window of Windows, and no larger than that one: one line to type, and two buttons. The arrows bring back
//! what was typed before.
use crate::state::*;
use crate::ui::*;
use smooth_core::i18n::tr;

const W: f32 = 400.0;
const PAD: f32 = 14.0;
const HEAD: f32 = 26.0;
const FIELD: f32 = 38.0;
const BUTTON: f32 = 32.0;

pub fn size(ctx: Ctx) -> (f32, f32) {
    (W.min(ctx.w - 24.0), PAD + HEAD + FIELD + 12.0 + BUTTON + PAD)
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    ui.text(tr("Run"), a.cut_top(HEAD).inset(4.0, 0.0).offset(0.0, -3.0), 14.0, 600, c.text);
    ui.field(a.cut_top(FIELD), Field::Run, tr("Program, folder, file or address"), Some(g::PROMPT), 13.5);
    a.cut_top(12.0);
    let typed = st.draft(Field::Run).trim().to_string();
    let w = ui.p.measure(tr("Open"), 13.0, 600) + 40.0;
    ui.button(a.cut_right(w), None, tr("Open"), Kind::Primary, Act::RunLine(typed.clone(), false));
    a.cut_right(8.0);
    let w = (ui.p.measure(tr("Run as administrator"), 13.0, 600) + 50.0).min(a.w);
    ui.button(a.cut_right(w), Some(g::SHIELD), tr("Run as administrator"), Kind::Quiet, Act::RunLine(typed, true));
}

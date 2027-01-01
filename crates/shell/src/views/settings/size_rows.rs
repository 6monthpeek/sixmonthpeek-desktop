//! How large everything is: the bar, the dock and the panels, and those panels that have a size of their own.
use super::*;
use crate::views;
use smooth_core::config::Size;
use smooth_core::dock::Row;
use smooth_core::sizes::Fit;

pub const SIZES: [(Size, &str); 4] = [(Size::Small, "Small"), (Size::Normal, "Normal"), (Size::Large, "Large"), (Size::Larger, "Larger")];

fn word(s: Size) -> &'static str {
    SIZES.iter().find(|x| x.0 == s).map_or("", |x| tr(x.1))
}
pub(super) fn rows(l: &mut List) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    l.section(tr("Size"));
    l.pick(tr("Bar"), "", picks!(cfg.general.size, general.size; tr("Small") => Size::Small, tr("Normal") => Size::Normal, tr("Large") => Size::Large, tr("Larger") => Size::Larger));
    if cfg.dock.on {
        let label = if cfg.sizes.dock == Fit::Same { tr("Like the bar") } else { word(cfg.row_size(Row::Dock)) };
        l.select(tr("Dock"), "", label, Menu::Size(SizeOf::Dock));
    }
    let label = if cfg.sizes.panels == Fit::Same { tr("Like the bar") } else { word(cfg.panel_size("")) };
    l.select(tr("Panels"), tr("Right-click one to give it a size of its own"), label, Menu::Size(SizeOf::Panels));
    for w in views::panels() {
        if let Some(s) = views::name(&w).and_then(|n| cfg.sizes.own.get(n)) {
            // The windows of an app have no name of their own here.
            let name = if matches!(w, What::Windows(_)) { tr("All windows").into() } else { views::title(st, &w) };
            l.select(&name, "", word(*s), Menu::Size(SizeOf::Own(Box::new(w))));
        }
    }
}

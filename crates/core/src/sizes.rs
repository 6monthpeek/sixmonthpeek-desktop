//! How large the bar, the dock and what opens from them are, each by itself. `General::size` is that of the bar, and the others
//! can go by it.
use crate::config::{Config, Size};
use crate::dock::Row;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A size, or that of the bar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Fit {
    #[default]
    Same,
    Small,
    Normal,
    Large,
    Larger,
}
impl Fit {
    pub fn of(s: Size) -> Fit {
        match s {
            Size::Small => Fit::Small,
            Size::Normal => Fit::Normal,
            Size::Large => Fit::Large,
            Size::Larger => Fit::Larger,
        }
    }
    fn or(self, bar: Size) -> Size {
        match self {
            Fit::Same => bar,
            Fit::Small => Size::Small,
            Fit::Normal => Size::Normal,
            Fit::Large => Size::Large,
            Fit::Larger => Size::Larger,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sizes {
    pub dock: Fit,
    pub panels: Fit,
    /// Panels with a size of their own, by name.
    pub own: BTreeMap<String, Size>,
}
impl Default for Sizes {
    fn default() -> Self {
        Self { dock: Fit::Same, panels: Fit::Normal, own: BTreeMap::new() }
    }
}

impl Config {
    pub fn row_size(&self, row: Row) -> Size {
        match row {
            Row::Bar => self.general.size,
            Row::Dock => self.sizes.dock.or(self.general.size),
        }
    }
    pub fn panel_size(&self, name: &str) -> Size {
        self.sizes.own.get(name).copied().unwrap_or(self.sizes.panels.or(self.general.size))
    }
    /// How much larger than the row it opens at a panel is drawn.
    pub fn zoom(&self, row: Row, name: &str) -> f32 {
        self.panel_size(name).factor() / self.row_size(row).factor()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_has_its_own_size() {
        let mut c = Config::default();
        c.general.size = Size::Larger;
        assert_eq!((c.row_size(Row::Bar), c.row_size(Row::Dock), c.panel_size("quick")), (Size::Larger, Size::Larger, Size::Normal));
        assert!((c.zoom(Row::Bar, "quick") - 1.0 / 1.3).abs() < 1e-6);
        c.sizes.dock = Fit::Small;
        c.sizes.own.insert("quick".into(), Size::Large);
        assert_eq!((c.row_size(Row::Bar), c.row_size(Row::Dock)), (Size::Larger, Size::Small));
        assert_eq!((c.panel_size("quick"), c.panel_size("start")), (Size::Large, Size::Normal));
        assert!((c.zoom(Row::Dock, "start") - 1.0 / 0.88).abs() < 1e-6, "a panel is as large at either row");
        c.sizes.panels = Fit::Same;
        assert_eq!(c.zoom(Row::Bar, "start"), 1.0);
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()).sizes, c.sizes);
    }
    #[test]
    fn whoever_had_one_size_for_all_keeps_that() {
        let c = Config::parse("[general]\nsize = 'large'\n[bar]\nedge = 'top'");
        assert_eq!((c.sizes.panels, c.zoom(Row::Bar, "home"), c.bar.floating_panels), (Fit::Same, 1.0, false));
        assert_eq!(Config::parse("").sizes, Sizes::default());
        assert!(Config::parse("").bar.floating_panels);
        // One that cannot be read does not cost the others.
        let c = Config::parse("[sizes]\npanels = 'huge'\ndock = 'small'");
        assert_eq!((c.sizes.dock, c.sizes.panels), (Fit::Small, Fit::Normal));
    }
}

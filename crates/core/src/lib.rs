//! Everything the shell decides without asking Windows. All of it is unit-tested.
pub mod agents;
pub mod arrange;
pub mod bar_clock;
pub mod bubble;
pub mod calc;
pub mod codes;
pub mod config;
pub mod connect;
pub mod date;
pub mod dock;
pub mod edit;
pub mod eye;
pub mod feeds;
pub mod gesture;
pub mod guests;
pub mod i18n;
pub mod identity;
pub mod ics;
pub mod layout;
pub mod listing;
pub mod picture;
pub mod looks;
pub mod quickadd;
pub mod release;
pub mod removal;
pub mod search;
pub mod start;
pub mod stash;
pub mod store;
pub mod tasks;
pub mod toast;
pub mod told;
pub mod tray;
pub mod tray_menu;

pub use smooth_shapes::{color, geom, rect, Rect};

pub use identity::{APP, ORIGIN};

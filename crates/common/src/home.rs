//! Where the parts of a larger program keep what they remember: one folder of that program instead of several of their own.
use std::{ffi::OsString, path::{Path, PathBuf}, sync::OnceLock};

/// What that program is called (`smooth_core::APP`), for the title of a box.
pub const APP: &str = "Sixmonthpeek Desktop";

static DIR: OnceLock<PathBuf> = OnceLock::new();

/// Call it first. Without it everything stays where the separate programs have it.
pub fn set(dir: PathBuf) {
    let _ = std::fs::create_dir_all(&dir);
    let _ = DIR.set(dir);
}

pub fn dir() -> Option<&'static PathBuf> {
    DIR.get()
}

/// How the larger program looks and what it speaks. Taken where the user has chosen nothing here.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Look {
    pub light: bool,
    /// 0x00BBGGRR
    pub accent: u32,
    pub lang: crate::Lang,
    /// Whether the bars of the file manager and the terminal let what is behind them through, in the colours of the bar.
    pub clear: bool,
    /// Is there glass at all, and how dark is it?
    pub glass: bool,
    pub tint: f32,
    /// Corners are square there.
    pub square: bool,
    /// Letters typed in a folder leave only the names with them. Otherwise they go to the next name that begins with them.
    pub typing_filters: bool,
    /// New windows fly out of the bar there.
    pub flies: bool,
}
static ASK: OnceLock<fn() -> Look> = OnceLock::new();
static LOOK: std::sync::Mutex<Option<Look>> = std::sync::Mutex::new(None);

/// `ask` is called again on every `style::msg()`.
pub fn set_look(ask: fn() -> Look) {
    let _ = ASK.set(ask);
    refresh_look();
}

pub fn look() -> Option<Look> {
    *LOOK.lock().unwrap()
}

pub(crate) fn refresh_look() {
    if let Some(ask) = ASK.get() {
        let now = ask();
        *LOOK.lock().unwrap() = Some(now);
    }
}

static OPENER: OnceLock<fn(&Path) -> bool> = OnceLock::new();

/// `open` shows a folder in the file manager of somebody else, if that is the one to use. `true` when it did.
pub fn set_opener(open: fn(&Path) -> bool) {
    let _ = OPENER.set(open);
}

pub fn opened(folder: &Path) -> bool {
    OPENER.get().is_some_and(|open| open(folder))
}

/// In place of %APPDATA%.
pub fn roaming() -> Option<OsString> {
    dir().map(|d| d.clone().into_os_string()).or_else(|| std::env::var_os("APPDATA"))
}

/// In place of %LOCALAPPDATA%.
pub fn local() -> Option<OsString> {
    dir().map(|d| d.clone().into_os_string()).or_else(|| std::env::var_os("LOCALAPPDATA"))
}

/// In place of %ProgramData%.
pub fn shared() -> PathBuf {
    dir().cloned().unwrap_or_else(|| crate::launch::program_data_dir().into())
}

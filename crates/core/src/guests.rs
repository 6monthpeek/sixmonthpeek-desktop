//! File Pilot and RustWTM are programs of other people. Where they are installed they do the work of our file manager and
//! our task manager; where they are not, ours do. They are never inside this program: each comes from its own makers, and
//! so do its new versions. In here is what can be decided about them without asking Windows.
use crate::config::{FilesIn, General, TasksIn};
use crate::release::{self, Release, Version};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Guest {
    FilePilot,
    RustWtm,
}
use Guest::*;

impl Guest {
    pub const ALL: [Guest; 2] = [FilePilot, RustWtm];

    pub fn name(self) -> &'static str {
        match self {
            FilePilot => "File Pilot",
            RustWtm => "RustWTM",
        }
    }
    pub fn exe(self) -> &'static str {
        match self {
            FilePilot => "FPilot.exe",
            RustWtm => "rustwtm.exe",
        }
    }
    /// Where everybody gets it.
    pub fn page(self) -> &'static str {
        match self {
            FilePilot => "https://filepilot.tech/download",
            RustWtm => "https://github.com/RustWTM/RustWTM/releases/latest",
        }
    }
    /// Is this the one that is to open folders, or to show the tasks, once it is there?
    pub fn chosen(self, g: &General) -> bool {
        match self {
            FilePilot => g.own_files && g.files_in == FilesIn::FilePilot,
            // A program that somebody has picked by hand goes first.
            RustWtm => g.own_tasks && g.tasks_in == TasksIn::Rustwtm && g.tasks_exe.is_empty(),
        }
    }
    /// It ended with this a moment after it was started. Did it fail to open? RustWTM says so with any number. What those
    /// of File Pilot mean is written down nowhere, so with it only a crash counts.
    pub fn failed(self, code: u32) -> bool {
        match self {
            FilePilot => code >= 0xC000_0000,
            RustWtm => code != 0,
        }
    }
}

/// The terms one accepts by installing File Pilot.
pub const TERMS: &str = "https://filepilot.tech/terms";
/// The newest release of RustWTM.
pub const RUSTWTM: &str = "https://api.github.com/repos/RustWTM/RustWTM/releases/latest";
/// The versions of File Pilot that winget has: a folder for each.
pub const FILE_PILOT: &str = "https://api.github.com/repos/microsoft/winget-pkgs/contents/manifests/v/Voidstar/FilePilot";
/// What winget calls it.
pub const PACKAGE: &str = "Voidstar.FilePilot";
/// Nothing that is installed from here has a reason to be bigger.
pub const LARGEST: u64 = 160 << 20;

/// The installer of RustWTM, from the answer of `RUSTWTM`.
pub fn installer(json: &str) -> Option<Release> {
    release::read_of(json, "RustWTM/RustWTM", |v| format!("RustWTM-{v}-x64.msi"), LARGEST)
}
/// The newest version among the folders `FILE_PILOT` answers with.
pub fn newest(json: &str) -> Option<Version> {
    let all: serde_json::Value = serde_json::from_str(json).ok()?;
    all.as_array()?.iter().filter(|e| e["type"] == "dir").filter_map(|e| version(e["name"].as_str()?)).max()
}
/// `0.8.5`, and the `0.7.0.0` in the file of a program. What is missing is 0, and a fourth number means nothing.
pub fn version(s: &str) -> Option<Version> {
    let n: Option<Vec<u32>> = s.trim().split('.').map(|p| p.parse().ok().filter(|_| p.bytes().all(|b| b.is_ascii_digit()))).collect();
    match n?[..] {
        [a, b] => Some(Version(a, b, 0)),
        [a, b, c] | [a, b, c, _] => Some(Version(a, b, c)),
        _ => None,
    }
}
/// A folder for the command line of File Pilot. The backslash that ends a drive stands there twice: from `"C:\"`, the way
/// Windows writes it, File Pilot makes some other folder.
pub fn folder(path: &str) -> String {
    let end = path.trim_end_matches('\\').len();
    format!("\"{path}{}\"", &path[end..])
}

/// What came of an installation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended {
    Well,
    /// Somebody said no.
    Declined,
    Badly(u32),
}
/// What the installer of Windows means by the number it ends with.
pub fn msi(code: u32) -> Ended {
    match code {
        // The last two want a restart at some time.
        0 | 1641 | 3010 => Ended::Well,
        1602 | 1223 => Ended::Declined,
        c => Ended::Badly(c),
    }
}

/// Is there something to offer: one that is wanted and not here, to somebody who has not been asked yet?
pub fn offer(g: &General, here: impl Fn(Guest) -> bool) -> bool {
    g.welcomed && !g.guests_offered && Guest::ALL.into_iter().any(|x| x.chosen(g) && !here(x))
}

/// Kept in `guests.json`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Told {
    /// The version of File Pilot that was last said to be out.
    pub file_pilot: String,
}
impl Told {
    /// Whether to say that there is a newer one. Once for every version.
    pub fn news(&mut self, have: Version, newest: Version) -> bool {
        let text = newest.to_string();
        newest > have && std::mem::replace(&mut self.file_pilot, text.clone()) != text
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Config, FilesIn, TasksIn};

    #[test]
    fn settings_from_before_want_both() {
        // As Smooth Desktop writes them.
        let g = Config::parse("[general]\nown_files = true\nown_tasks = true\nwelcomed = true\n").general;
        assert!(Guest::ALL.into_iter().all(|x| x.chosen(&g)));
        // Whoever has left folders to Windows there has them left to Windows here.
        let g = Config::parse("[general]\nown_files = false\n").general;
        assert!(!FilePilot.chosen(&g) && RustWtm.chosen(&g));
        let g = Config::parse("[general]\nfiles_in = \"built-in\"\ntasks_in = \"rustwtm\"\n").general;
        assert_eq!((g.files_in, g.tasks_in, g.own_files), (FilesIn::BuiltIn, TasksIn::Rustwtm, true));
        assert!(!FilePilot.chosen(&g) && RustWtm.chosen(&g));
        // Another program that somebody has picked by hand is what is wanted, and nothing is offered in its place.
        let g = Config::parse("[general]\nwelcomed = true\ntasks_exe = 'C:\\Tools\\Tasks.exe'\n").general;
        assert!(FilePilot.chosen(&g) && !RustWtm.chosen(&g) && !offer(&g, |x| x == FilePilot));
    }
    #[test]
    fn asked_once_and_only_about_what_is_missing() {
        let mut g = General { welcomed: true, ..Default::default() };
        assert!(offer(&g, |_| false) && offer(&g, |x| x == FilePilot) && offer(&g, |x| x == RustWtm));
        assert!(!offer(&g, |_| true), "both are here");
        g.tasks_in = TasksIn::BuiltIn;
        assert!(!offer(&g, |x| x == FilePilot), "nobody wants the one that is missing");
        g.guests_offered = true;
        assert!(!offer(&g, |_| false), "it was asked before");
        // One question at a time: the welcome comes first.
        assert!(!offer(&General::default(), |_| false));
        // What was answered is answered, also when all settings are as they were at first.
        let mut c = Config::default();
        c.general.guests_offered = true;
        c.restore();
        assert!(c.general.guests_offered);
    }

    fn github(change: impl Fn(&mut serde_json::Value)) -> Option<Release> {
        let mut v = serde_json::json!({
            "tag_name": "v0.47.0", "draft": false, "prerelease": false,
            "assets": [
                { "name": "RustWTM-0.47.0-x64.msi.sha256", "size": 88, "digest": "sha256:c68ea5e96da77d7136b6212f79cca34e4dfc8aa4d20ab4eb2577c8f6abffd8eb",
                  "browser_download_url": "https://github.com/RustWTM/RustWTM/releases/download/v0.47.0/RustWTM-0.47.0-x64.msi.sha256" },
                { "name": "RustWTM-0.47.0-x64.msi", "size": 42364928, "digest": "sha256:9f82536c3330fe46272e8a48947e95e7ce4832f577df98ece037d5ebef4002f1",
                  "browser_download_url": "https://github.com/RustWTM/RustWTM/releases/download/v0.47.0/RustWTM-0.47.0-x64.msi" },
            ],
        });
        change(&mut v);
        installer(&v.to_string())
    }
    #[test]
    fn the_installer_of_rustwtm() {
        let r = github(|_| ()).unwrap();
        assert_eq!((r.version, r.size), (Version(0, 47, 0), 42364928));
        assert!(r.url.ends_with("/v0.47.0/RustWTM-0.47.0-x64.msi") && r.sum.starts_with("9f82536c"));
        // Nothing that cannot be checked is ever started.
        assert_eq!(github(|v| v["assets"][1]["digest"] = serde_json::Value::Null), None);
        assert_eq!(github(|v| v["assets"][1]["digest"] = "sha256:1234".into()), None);
        assert_eq!(github(|v| v["prerelease"] = true.into()), None);
        assert_eq!(github(|v| v["assets"][1]["size"] = (LARGEST + 1).into()), None);
        assert_eq!(github(|v| v["assets"][1]["browser_download_url"] = "https://github.com/RustWTM-/RustWTM/releases/download/v0.47.0/RustWTM-0.47.0-x64.msi".into()), None);
        assert_eq!(github(|v| v["assets"][1]["name"] = "RustWTM-0.46.0-x64.msi".into()), None, "of another version");
        assert_eq!((installer(""), installer("[]")), (None, None));
    }
    #[test]
    fn the_newest_file_pilot() {
        let list = r#"[{"name":"0.6.3","type":"dir"},{"name":"0.8.10","type":"dir"},{"name":"0.8.5","type":"dir"},{"name":"9.9.9.yaml","type":"file"},{"name":"Beta","type":"dir"}]"#;
        assert_eq!(newest(list), Some(Version(0, 8, 10)));
        assert_eq!((newest("[]"), newest("{\"message\":\"rate limit\"}"), newest("")), (None, None, None));
    }
    #[test]
    fn numbers_of_versions() {
        assert_eq!([version("0.8.5"), version("0.7.0.0"), version("1.0"), version(" 0.47.0 ")], [Some(Version(0, 8, 5)), Some(Version(0, 7, 0)), Some(Version(1, 0, 0)), Some(Version(0, 47, 0))]);
        assert_eq!(["", "1", "a.b", "1.-2.3", "1.2.3.4.5", "1.2 beta"].map(version), [None; 6]);
    }
    #[test]
    fn a_program_that_does_not_open() {
        const CRASH: u32 = 0xC000_0005;
        assert!(FilePilot.failed(CRASH) && RustWtm.failed(CRASH) && RustWtm.failed(1));
        // A second File Pilot may hand its folder to the first and end with whatever it likes.
        assert!(!FilePilot.failed(0) && !FilePilot.failed(1) && !RustWtm.failed(0));
    }
    #[test]
    fn folders_on_a_command_line() {
        assert_eq!([folder(r"C:\"), folder(r"D:\My files")], [r#""C:\\""#, r#""D:\My files""#]);
    }
    #[test]
    fn what_the_installer_of_windows_says() {
        assert_eq!([0, 3010, 1641].map(msi), [Ended::Well; 3]);
        assert_eq!([1602, 1223].map(msi), [Ended::Declined; 2]);
        assert_eq!(msi(1603), Ended::Badly(1603));
    }
    #[test]
    fn a_new_version_is_news_once() {
        let mut t = Told::default();
        let (old, new) = (Version(0, 7, 0), Version(0, 8, 5));
        assert!(!t.news(new, new) && !t.news(new, old) && t == Told::default());
        assert!(t.news(old, new) && !t.news(old, new));
        assert!(t.news(old, Version(0, 8, 6)));
    }
}

//! What tells this program from Smooth Desktop, which it grew out of. Both may be on one computer: neither may take the
//! windows, the files, the tasks or the entries in the registry of the other for its own.

/// The one place the product name lives.
pub const APP: &str = "Sixmonthpeek Desktop";
/// The program this one was made from. The translations still name it, and its settings are taken over once.
pub const ORIGIN: &str = "Smooth Desktop";

/// The program, as it is installed and as a release has it.
pub const EXE: &str = "sixmonthpeek-desktop.exe";
/// Its copies in a folder that only an administrator can change: the helper for the keys and the shell of permanent mode.
pub const KEYS_EXE: &str = "sixmonthpeek-keys.exe";
pub const SHELL_EXE: &str = "sixmonthpeek-shell.exe";
/// What the file manager and the task manager are called by Windows. Pins in the settings go by these names.
pub const PARTS: [&str; 3] = ["SixmonthpeekDesktop.Files", "SixmonthpeekDesktop.Tasks", "SixmonthpeekDesktop.Terminal"];

/// The same names in Smooth Desktop.
pub const ORIGIN_EXES: [&str; 3] = ["smooth-desktop", "smooth-shell", "smooth-keys"];
/// Its hidden window, and the message that window ends the program for (with 2 for the first parameter).
pub const ORIGIN_HOST: &str = "SmoothShellHost";
pub const ORIGIN_CALL: &str = "SmoothShellCall";
const ORIGIN_PARTS: [&str; 3] = ["SmoothDesktop.Files", "SmoothDesktop.Tasks", "SmoothDesktop.Terminal"];

/// Does this line start a program of Smooth Desktop? It writes the same lines into the registry as we do.
pub fn of_origin(line: &str) -> bool {
    let line = line.trim().to_lowercase();
    let program = match line.strip_prefix('"') {
        Some(rest) => rest.split('"').next().unwrap_or(rest),
        None => &line[..line.find(".exe").map_or(line.len(), |at| at + 4)],
    };
    let name = program.rsplit(['\\', '/']).next().unwrap_or(program);
    ORIGIN_EXES.iter().any(|n| name.starts_with(n))
}

/// The texts of a language with our name in them. The files in `lang/` stay as Smooth Desktop has them, so that its new
/// translations can be taken over without a conflict.
pub fn renamed(texts: &str) -> String {
    let mut out = String::with_capacity(texts.len() + 512);
    for line in texts.replace(ORIGIN, APP).split_inclusive('\n') {
        if line.contains("rollback.bat") {
            // The folder with the way back is ours, whatever the language calls a folder.
            out.push_str(&line.replace("Smooth", APP));
        } else {
            out.push_str(line);
        }
    }
    out
}

/// The settings of Smooth Desktop as ours.
pub fn adopted(settings: &str) -> String {
    ORIGIN_PARTS.iter().zip(PARTS).fold(settings.to_string(), |s, (was, is)| s.replace(was, is))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn whose_line_it_is() {
        for theirs in [
            r#""C:\Users\x\Downloads\smooth-desktop.exe" --files "%1""#,
            r#""C:\Program Files\Smooth\smooth-keys.exe" --taskmgr"#,
            r#""C:\Program Files\Smooth\Smooth-Shell.exe""#,
            r"C:\x\smooth-desktop.exe --files D:\some\folder",
            r#""C:\x\smooth-desktop (1).exe" --files "%1""#,
        ] {
            assert!(of_origin(theirs), "{theirs}");
        }
        for other in [
            r#""C:\Users\x\AppData\Local\Programs\Sixmonthpeek Desktop\sixmonthpeek-desktop.exe" --files "%1""#,
            r#""C:\smooth-desktop\other.exe" --files "%1""#,
            r#""C:\a.exe" --files "C:\smooth-desktop.exe""#,
            "",
        ] {
            assert!(!of_origin(other), "{other}");
        }
    }
    #[test]
    fn texts_carry_our_name() {
        let t = renamed("Install Smooth Desktop = Smooth Desktop’u yükle\nrun rollback.bat from the Smooth folder = rollback.bat w folderze Smooth\nSmooth screenshots = Zrzuty ekranu Smooth\n");
        assert_eq!(
            t,
            "Install Sixmonthpeek Desktop = Sixmonthpeek Desktop’u yükle\nrun rollback.bat from the Sixmonthpeek Desktop folder = rollback.bat w folderze Sixmonthpeek Desktop\nSmooth screenshots = Zrzuty ekranu Smooth\n"
        );
    }
    #[test]
    fn pins_of_the_parts_come_along() {
        let was = "[bar]\nedge = \"top\"\npins = [\"SmoothDesktop.Files\", \"zen.exe\", \"SmoothDesktop.Tasks\"]\n";
        assert_eq!(adopted(was), "[bar]\nedge = \"top\"\npins = [\"SixmonthpeekDesktop.Files\", \"zen.exe\", \"SixmonthpeekDesktop.Tasks\"]\n");
    }

    /// Reads the sources: a merge from Smooth Desktop must not bring its names back into what the program does or says.
    #[test]
    fn no_name_of_smooth_desktop_is_left() {
        const OLD: [&str; 9] = ["Smooth Desktop", "smooth-desktop", "smooth-shell.exe", "smooth-keys", "SmoothDesktop", "SmoothShellHost", "SmoothDeskHost", "laroping/", "\"ProgramFiles\", \"Smooth\""];
        fn walk(dir: &Path, found: &mut Vec<String>) {
            for f in std::fs::read_dir(dir).unwrap().flatten().map(|f| f.path()) {
                if f.is_dir() {
                    walk(&f, found);
                } else if f.extension().is_some_and(|e| e == "rs") && !f.ends_with("identity.rs") {
                    let text = std::fs::read_to_string(&f).unwrap();
                    // The tests may name whomever they like, and so may the comments.
                    let code = text.split("#[cfg(test)]\nmod tests").next().unwrap_or_default();
                    for (n, line) in code.lines().enumerate().filter(|(_, l)| !l.trim_start().starts_with("//")) {
                        if OLD.iter().any(|o| line.contains(o)) {
                            found.push(format!("{}:{}: {}", f.display(), n + 1, line.trim().chars().take(120).collect::<String>()));
                        }
                    }
                }
            }
        }
        let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let mut found = vec![];
        for c in std::fs::read_dir(crates).unwrap().flatten() {
            walk(&c.path().join("src"), &mut found);
        }
        assert!(found.is_empty(), "{} places:\n{}", found.len(), found.join("\n"));
    }
}

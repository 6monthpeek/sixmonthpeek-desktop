//! What an agent needs to tell the bar how it stands: files for its own system of plugins. Its own program takes them in and
//! throws them out again, so that nobody else writes into its settings. `shell/connect.rs` hands them over.
use crate::release::Version;
use serde_json::{json, Value};

pub const NAME: &str = "sixmonthpeek-desktop";
/// Claude Code takes plugins from a list, which is ours and has this one in it.
pub const LIST: &str = "sixmonthpeek";

pub const HERMES: [(&str, &str); 3] = [
    ("plugin.yaml", include_str!("../../../integrations/hermes/plugin.yaml")),
    ("__init__.py", include_str!("../../../integrations/hermes/__init__.py")),
    ("board.py", include_str!("../../../integrations/hermes/board.py")),
];

/// The oldest Claude Code this was tried with. One that does not know `args` would start us without them, which is the bar.
pub const OLDEST: Version = Version(2, 1, 220);
/// And the oldest Codex.
pub const OLDEST_CODEX: Version = Version(0, 172, 0);
/// Since then it tells when a turn is interrupted. Before, it takes none of the hooks when there is one it does not know.
const INTERRUPT: Version = Version(2, 1, 335);
const ABOUT: &str = "Tells Sixmonthpeek Desktop which sessions are at work, wait for you or are done. Never what they are about.";
const PAGE: &str = "https://github.com/6monthpeek/sixmonthpeek-desktop";

/// Whoever takes plugins keeps what it has for as long as the number is the same. So the number follows from what is in it, and
/// not from the version of this program: Codex would ask again every time.
fn number(of: &str) -> String {
    let n = of.bytes().fold(0x811c_9dc5_u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193));
    format!("1.0.{n}")
}
/// Paths and texts of a list with one plugin in it, which has nothing but these hooks. `about` is where its own description goes.
fn list(about: &'static str, hooks: impl Iterator<Item = (&'static str, Value)>) -> Vec<(&'static str, String)> {
    let hooks: Value = hooks.map(|(name, hook)| (name.to_string(), json!([{ "hooks": [hook] }]))).collect();
    let hooks = json!({ "description": ABOUT, "hooks": hooks });
    let maker = json!({ "name": "6monthpeek" });
    let plugin = json!({ "name": NAME, "version": number(&hooks.to_string()), "description": ABOUT, "author": maker, "homepage": PAGE, "license": "GPL-3.0-only" });
    let list = json!({ "name": LIST, "description": ABOUT, "owner": maker, "plugins": [{ "name": NAME, "source": "./plugin", "description": ABOUT }] });
    [(".claude-plugin/marketplace.json", list), (about, plugin), ("plugin/hooks/hooks.json", hooks)].map(|(path, v)| (path, format!("{v:#}\n"))).into()
}

/// For Claude Code of this version, and a program of ours that is there.
pub fn claude_code(exe: &str, theirs: Version) -> Vec<(&'static str, String)> {
    let names = ["UserPromptSubmit", "PostToolUse", "PostToolUseFailure", "PermissionRequest", "Notification", "Stop", "StopFailure", "SessionEnd"];
    let names = names.into_iter().chain((theirs >= INTERRUPT).then_some("Interrupt"));
    // What it does not wait for it does not run either when it is about to end.
    list("plugin/.claude-plugin/plugin.json", names.map(|name| (name, json!({ "type": "command", "command": exe, "args": ["--agent", "claude-code"], "async": name != "SessionEnd" }))))
}
/// For Codex, which reads lists of the same kind. It hands the command to cmd or to PowerShell, and only like this both of them
/// read the same in it. PowerShell takes a second to start, so nothing is asked for after every tool.
pub fn codex(exe: &str) -> Vec<(&'static str, String)> {
    let command = format!(r#"cmd --% /d /c ""{exe}" --agent codex""#);
    // Longer than 3 seconds it never waits for the last one.
    let hooks = [("UserPromptSubmit", 20), ("PermissionRequest", 20), ("Stop", 20), ("Interrupt", 3)];
    list("plugin/.codex-plugin/plugin.json", hooks.into_iter().map(|(name, seconds)| (name, json!({ "type": "command", "command": command, "async": true, "timeout": seconds }))))
}

/// Is it switched on, by the settings of Codex? And if it is, has somebody allowed its hooks? Codex asks for that by itself.
pub fn on_in_codex(settings: &str) -> Option<bool> {
    let all: toml::Table = settings.parse().ok()?;
    let name = format!("{NAME}@{LIST}");
    all.get("plugins")?.get(&name)?.get("enabled")?.as_bool().filter(|on| *on)?;
    let allowed = all.get("hooks").and_then(|h| h.get("state")?.as_table()).is_some_and(|t| t.keys().any(|k| k.starts_with(&format!("{name}:"))));
    Some(allowed)
}
/// Is it switched on, by the settings of Claude Code?
pub fn on_in_claude_code(settings: &str) -> bool {
    serde_json::from_str::<Value>(settings).is_ok_and(|v| v["enabledPlugins"][format!("{NAME}@{LIST}")] == true)
}

/// The same by those of Hermes Agent. Of YAML this knows a list with a line for each, which is what Hermes writes, and one in
/// brackets.
pub fn on_in_hermes(settings: &str) -> bool {
    let ours = |s: &str| s.trim().trim_matches(['"', '\'']) == NAME;
    let (mut plugins, mut list) = (false, None);
    for line in settings.lines() {
        let line = line.split(" #").next().unwrap_or("").trim_end();
        let text = line.trim_start();
        let far = line.len() - text.len();
        if text.is_empty() || text.starts_with('#') {
            continue;
        }
        if far == 0 && !text.starts_with('-') {
            (plugins, list) = (text == "plugins:", None);
        } else if !plugins {
            continue;
        } else if let Some(rest) = text.strip_prefix("enabled:") {
            if rest.trim().trim_matches(['[', ']']).split(',').any(ours) {
                return true;
            }
            list = Some(far);
        } else if let Some(item) = text.strip_prefix('-').filter(|_| list.is_some_and(|l| far >= l)) {
            if ours(item) {
                return true;
            }
        } else {
            list = None;
        }
    }
    false
}

/// `2.1.220 (Claude Code)`
pub fn version(said: &str) -> Option<Version> {
    said.split_whitespace().find_map(Version::parse)
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXE: &str = r"C:\Users\Zoë\AppData\Local\Programs\Sixmonthpeek Desktop\sixmonthpeek-desktop.exe";

    #[test]
    fn hooks_that_this_claude_code_knows() {
        let hooks = |v| {
            let files = claude_code(EXE, v);
            serde_json::from_str::<Value>(&files.iter().find(|f| f.0.ends_with("hooks.json")).unwrap().1).unwrap()["hooks"].clone()
        };
        let old = hooks(OLDEST);
        assert!(old["Interrupt"].is_null() && hooks(INTERRUPT)["Interrupt"].is_array());
        assert_eq!(old.as_object().unwrap().len() + 1, hooks(Version(3, 0, 0)).as_object().unwrap().len());
        for (name, h) in hooks(INTERRUPT).as_object().unwrap() {
            let h = &h[0]["hooks"][0];
            assert_eq!((&h["command"], &h["args"]), (&json!(EXE), &json!(["--agent", "claude-code"])), "{name}");
            // Claude Code never waits for these. It does not run what it need not wait for when it ends, though.
            assert_eq!(h["async"].as_bool(), Some(name != "SessionEnd"), "{name}");
            // Every one of them means something to us.
            let more = if name == "Notification" { r#","notification_type":"permission_prompt""# } else { "" };
            assert!(crate::told::translate(crate::told::Source::ClaudeCode, &format!(r#"{{"session_id":"s","hook_event_name":"{name}"{more}}}"#)).is_some(), "{name}");
        }
    }
    #[test]
    fn a_list_with_one_plugin() {
        let files = claude_code(EXE, OLDEST);
        let read = |end: &str| serde_json::from_str::<Value>(&files.iter().find(|f| f.0.ends_with(end)).unwrap().1).unwrap();
        let (list, plugin) = (read("marketplace.json"), read("plugin.json"));
        assert_eq!((&list["name"], &list["plugins"][0]["name"], &plugin["name"]), (&json!(LIST), &json!(NAME), &json!(NAME)));
        // The number of the plugin says whether it is another one: they keep what they have as long as that is the same.
        let number = |exe: &str, v| serde_json::from_str::<Value>(&claude_code(exe, v)[1].1).unwrap()["version"].as_str().unwrap().to_string();
        assert!(Version::parse(plugin["version"].as_str().unwrap()).is_some());
        assert_eq!(number(EXE, OLDEST), number(EXE, OLDEST));
        assert!(number(EXE, OLDEST) != number(r"D:\other.exe", OLDEST) && number(EXE, OLDEST) != number(EXE, INTERRUPT));
        // Where the list says it is, there it is.
        let at = list["plugins"][0]["source"].as_str().unwrap().trim_start_matches("./");
        assert!(files.iter().any(|f| f.0 == format!("{at}/.claude-plugin/plugin.json")) && files.iter().any(|f| f.0 == format!("{at}/hooks/hooks.json")));
    }
    #[test]
    fn hooks_of_codex() {
        let files = codex(EXE);
        let read = |end: &str| serde_json::from_str::<Value>(&files.iter().find(|f| f.0.ends_with(end)).unwrap().1).unwrap();
        assert_eq!((&read("marketplace.json")["name"], &read(".codex-plugin/plugin.json")["name"]), (&json!(LIST), &json!(NAME)));
        let hooks = read("hooks.json")["hooks"].clone();
        // It starts a shell for each of them, which takes a second. So there is none for every tool.
        assert_eq!(hooks.as_object().unwrap().keys().collect::<std::collections::BTreeSet<_>>(), ["Interrupt", "PermissionRequest", "Stop", "UserPromptSubmit"].iter().map(|s| s.to_string()).collect::<Vec<_>>().iter().collect());
        for (name, h) in hooks.as_object().unwrap() {
            let h = &h[0]["hooks"][0];
            // Read the same way by cmd and by PowerShell, whichever it takes.
            assert_eq!(h["command"], format!(r#"cmd --% /d /c ""{EXE}" --agent codex""#), "{name}");
            assert_eq!((h["async"].as_bool(), h["timeout"].as_u64()), (Some(true), Some(if name == "Interrupt" { 3 } else { 20 })), "{name}");
            assert!(crate::told::translate(crate::told::Source::Codex, &format!(r#"{{"session_id":"s","hook_event_name":"{name}"}}"#)).is_some(), "{name}");
        }
    }
    #[test]
    fn is_it_on_in_codex() {
        let on = "model = \"x\"\n[plugins.\"sixmonthpeek-desktop@sixmonthpeek\"]\nenabled = true\n";
        let trust = "[hooks.state.\"sixmonthpeek-desktop@sixmonthpeek:hooks/hooks.json:stop:0:0\"]\ntrusted_hash = \"sha256:1\"\n";
        assert_eq!(on_in_codex(on), Some(false), "it has not asked yet");
        assert_eq!(on_in_codex(&format!("{on}{trust}")), Some(true));
        assert_eq!(on_in_codex(&format!("{on}{}", trust.replace("sixmonthpeek:", "else:"))), Some(false));
        for no in ["", "model = ", trust, &on.replace("true", "false"), &on.replace("@sixmonthpeek", "@else")] {
            assert_eq!(on_in_codex(no), None, "{no}");
        }
    }
    #[test]
    fn is_it_on_in_claude_code() {
        assert!(on_in_claude_code(r#"{"theme":"dark","enabledPlugins":{"a@b":true,"sixmonthpeek-desktop@sixmonthpeek":true}}"#));
        for no in ["", "{}", r#"{"enabledPlugins":{}}"#, r#"{"enabledPlugins":{"sixmonthpeek-desktop@sixmonthpeek":false}}"#, r#"{"enabledPlugins":{"sixmonthpeek-desktop@else":true}}"#] {
            assert!(!on_in_claude_code(no), "{no}");
        }
    }
    #[test]
    fn is_it_on_in_hermes() {
        let yes = [
            "model:\n  default: x\nplugins:\n  enabled:\n    - google\n    - sixmonthpeek-desktop\n    - weixin\n  disabled: []\n",
            "plugins:\r\n  enabled:\r\n  - sixmonthpeek-desktop   # ours\r\n",
            "plugins:\n  disabled:\n    - other\n  enabled: [google, 'sixmonthpeek-desktop']\nx: 1\n",
            "plugins:\n\n  # a remark\n  enabled:\n    # another\n    - \"sixmonthpeek-desktop\"\n",
        ];
        let no = [
            "",
            "plugins:\n  enabled:\n    - google\n  disabled:\n    - sixmonthpeek-desktop\n  entries:\n    sixmonthpeek-desktop:\n      allow_tool_override: false\n",
            "plugins:\n  enabled: []\nother:\n  enabled:\n    - sixmonthpeek-desktop\n",
            "plugins:\n  enabled:\n    - sixmonthpeek-desktop-2\n# - sixmonthpeek-desktop\n",
        ];
        assert!(yes.iter().all(|y| on_in_hermes(y)) && !no.iter().any(|n| on_in_hermes(n)));
    }
    #[test]
    fn the_version_in_what_it_says() {
        assert_eq!(version("2.1.220 (Claude Code)\r\n"), Some(OLDEST));
        assert_eq!(version("Claude Code v2.1.335"), Some(INTERRUPT));
        assert_eq!(version("codex-cli 0.172.0\n"), Some(OLDEST_CODEX));
        assert_eq!((version(""), version("command not found")), (None, None));
    }
    #[test]
    fn the_plugin_of_hermes_is_whole() {
        assert!(HERMES[0].1.lines().any(|l| l == format!("name: {NAME}")));
        assert!(HERMES.iter().all(|(_, text)| !text.is_empty()));
        // It looks for the window by its class, which has to be ours.
        assert!(HERMES[2].1.contains("SixmonthpeekShellHost"));
    }
}

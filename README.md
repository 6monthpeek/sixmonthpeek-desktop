# Sixmonthpeek Desktop

A desktop for Windows 11: the glass bar, Start, quick search and panels of [Smooth Desktop](https://github.com/laroping/smooth-desktop), on the way to becoming
one place for the tools you already like and the AI agents that work for you.

> **Early days.** There is no release yet, only the source. What is listed under *Planned* is not there yet.

![The look this starts from: quick settings, home panel and Start above the bar](docs/images/dark.webp)

## What is here

- Everything Smooth Desktop had on 31 December 2026 (commit `64ca357`, its 1.0.9 before release): the bar, Start, quick search, clipboard, screenshots,
  file manager and task manager, in one program written in Rust.
- A name and a place of its own. Both programs can be on one computer: this one has its own settings folder, tasks and entries in Windows, and leaves
  those of Smooth Desktop alone. Your settings from there are copied once, at the first start.
- Two shells cannot share the taskbar. If Smooth Desktop is running, this one asks before it takes over.
- The bar stays where it is when you show the desktop (<kbd>Win</kbd>+<kbd>D</kbd>).
- [File Pilot](https://filepilot.tech) as the file manager and [RustWTM](https://github.com/RustWTM/RustWTM) as the task manager. They are found when you have them
  and offered when you do not. Neither is bundled, so each keeps getting its own updates from its own makers. The built-in ones step in when one is missing.

- Your agents on the bar: [Hermes Agent](https://hermes-agent.nousresearch.com/docs), Claude Code and Codex, beside T3 Code. The pill says who is at work, who waits for you and who is done,
  and a click leads to the session or its window. *Settings, Notifications, Agents* connects them, with one click each. That adds a small plugin, which tells only how a session stands and
  never what it is about, and nothing of it leaves the computer.

## Planned

In this order:

1. A panel with all agents: since when, with how many helpers, and what stopped them.
2. A dock at the bottom while the bar stays at the top.
3. A page where you arrange all of it by dragging, on a picture of your screen.

## Trying it

Get [Rust](https://rustup.rs) and the Visual Studio C++ build tools, then:

```
cargo build --locked -p smooth-shell --profile fast
target\fast\smooth-desktop.exe --try
```

`--try` starts it beside the Windows taskbar: nothing is hidden and no keys are taken. The file still has its old name. Without `--try` it takes the place of the
taskbar, and `--quit` gives everything back at once. If the taskbar should ever stay hidden, `--restore` brings it back.

[docs/DESIGN.md](docs/DESIGN.md) explains how it works and why, [CONTRIBUTING.md](CONTRIBUTING.md) how to change it.

## Türkçe

Windows 11 için masaüstü kabuğu. Smooth Desktop'ın üzerine kuruludur. Klasörler File Pilot'ta, görevler RustWTM'de açılır; Hermes Agent, Claude Code ve Codex'in
durumu barda görünür. Sırada ajan paneli ve üst bar kalırken alta ayrı bir dock var. Henüz yayınlanmış sürüm yok, kaynaktan derlenir.

## Licence and thanks

Free software under the [GNU GPL, version 3](LICENSE). This is a changed version of [Smooth Desktop](https://github.com/laroping/smooth-desktop) by laroping (GPL-3.0), changed
since 31 December 2026. Smooth Desktop is a changed version of [Smooth](https://github.com/fursonek/smooth) by fursonek and its contributors (GPL-3.0). The file manager, the task
manager and what they share come from [WinRust](https://github.com/HuhDept/WinRust), © 2026 Lemxy, MIT or Apache-2.0 ([licenses/winrust](licenses/winrust)). The history of
this repository keeps who wrote what. Thank you all. The dock and the layout page follow ideas of [Hull](https://github.com/vyeos/hull) by vyeos.

`motion`, `shapes` and `compose` can be used in anything, under MIT or Apache 2.0. Weather data by [Open-Meteo](https://open-meteo.com), CC BY 4.0.

An independent project, not affiliated with or endorsed by Smooth Desktop, Hull, File Pilot, RustWTM, Nous Research or Microsoft. Windows is a trademark of Microsoft.
Problems with this version belong [here](https://github.com/6monthpeek/sixmonthpeek-desktop/issues), not there.

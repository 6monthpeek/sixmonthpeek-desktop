# Sixmonthpeek Desktop

A desktop for Windows 11: the glass bar, Start, quick search and panels of [Smooth Desktop](https://github.com/laroping/smooth-desktop), on the way to becoming
one place for the tools you already like and the AI agents that work for you.

> **Early days.** [Get the newest version](https://github.com/6monthpeek/sixmonthpeek-desktop/releases/latest). What is listed under *Planned* is not there yet.

![The look this starts from: quick settings, home panel and Start above the bar](docs/images/dark.webp)

## What is here

- Everything Smooth Desktop had on 31 December 2026 (its version 1.0.13): the bar, Start, quick search, clipboard, screenshots,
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
- A panel with all of them: who waits, who works and since when, with how many helpers, what stopped them and when a limit ends. It opens from the pill, the home panel, or an island of its own.
  Below them is how much is left of your plans in Claude Code, Codex and Antigravity, and when that starts over. They are asked when you open it, and no key or session is read for it.
- A dock: a second row of islands at another edge, while the bar stays where it is. Each hides and keeps its space on its own. It is there from the start, and gone when you do not want it.
- All apps in Start as a grid or as a list, by name, by use or by when they came. The list says why an app is where it is: how long you used it in the last thirty days, or since when it is here.
- A page where you arrange both by dragging, on a picture of your screen (*Settings, Layout*), with ready-made ways to begin with and every step to be taken back.
- A size each for the bar, the dock and the panels, and for any single panel with a right click.
- The limits of all accounts in Hermes Agent, with the plugin [Quota Board](https://github.com/6monthpeek/hermes-quota-board).

## Getting it

1. Download `sixmonthpeek-desktop.exe` from the [newest release](https://github.com/6monthpeek/sixmonthpeek-desktop/releases/latest), or `sixmonthpeek-desktop-arm64.exe` for Windows on ARM.
2. Put it into a folder of your own and open it. It takes the place of the taskbar. *Quit* in the menu of the bar gives that back at once.
3. *Settings, General* has a button that installs it, with an entry in Start and one in Installed apps.

It is not signed, so Windows may warn you that it does not know who made it. The release page shows the SHA-256 of each file. New versions are fetched from there, checked against it and put in
place while you are away; the one before comes back if a new one does not start. *Settings, About, Auto-update* switches that off.

## Planned

Answering an agent from the bar: at the moment a click leads to its window, and the answer is given there.

## Building it

Get [Rust](https://rustup.rs) and the Visual Studio C++ build tools, then:

```
cargo build --locked -p smooth-shell --profile fast
target\fast\sixmonthpeek-desktop.exe --try
```

`--try` starts it beside the Windows taskbar: nothing is hidden and no keys are taken. Without `--try` it takes the place of the
taskbar, and `--quit` gives everything back at once. If the taskbar should ever stay hidden, `--restore` brings it back.

[docs/DESIGN.md](docs/DESIGN.md) explains how it works and why, [CONTRIBUTING.md](CONTRIBUTING.md) how to change it.

## Türkçe

Windows 11 için masaüstü kabuğu. Smooth Desktop'ın üzerine kuruludur. Klasörler File Pilot'ta, görevler RustWTM'de açılır; Hermes Agent, Claude Code ve Codex'in
durumu barda ve kendi panelinde görünür. Bar yerinde kalırken başka bir kenarda ayrı bir dock açılabilir; adalar *Ayarlar, Yerleşim* sayfasında ekranın küçük bir resminde
sürüklenir. [En yeni sürümü indirip](https://github.com/6monthpeek/sixmonthpeek-desktop/releases/latest) açmanız yeterli. Dosya imzalı olmadığı için Windows uyarabilir.
Sonraki sürümler siz bilgisayar başında değilken kendiliğinden kurulur.

## Licence and thanks

Free software under the [GNU GPL, version 3](LICENSE). This is a changed version of [Smooth Desktop](https://github.com/laroping/smooth-desktop) by laroping (GPL-3.0), changed
since 31 December 2026. Smooth Desktop is a changed version of [Smooth](https://github.com/fursonek/smooth) by fursonek and its contributors (GPL-3.0). The file manager, the task
manager and what they share come from [WinRust](https://github.com/HuhDept/WinRust), © 2026 Lemxy, MIT or Apache-2.0 ([licenses/winrust](licenses/winrust)). The history of
this repository keeps who wrote what. Thank you all. The dock and the layout page follow ideas of [Hull](https://github.com/vyeos/hull) by vyeos, and the speed of the processor is read as there ([licenses/hull](licenses/hull)).
The signs of those who make the models are from [Lobe Icons](https://github.com/lobehub/lobe-icons) by LobeHub, MIT ([licenses/lobe-icons](licenses/lobe-icons)). They are trademarks of their owners and only say
whose model or plan is meant.

`motion`, `shapes` and `compose` can be used in anything, under MIT or Apache 2.0. Weather data by [Open-Meteo](https://open-meteo.com), CC BY 4.0.

An independent project, not affiliated with or endorsed by Smooth Desktop, Hull, File Pilot, RustWTM, Nous Research, Microsoft or any of the brands whose colours the themes are in. Windows is a trademark of Microsoft; the names of the brands are trademarks of their owners and only say which colours are meant.
Problems with this version belong [here](https://github.com/6monthpeek/sixmonthpeek-desktop/issues), not there.

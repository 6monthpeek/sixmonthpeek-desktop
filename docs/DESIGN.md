# How Sixmonthpeek Desktop works

Most of this was written for [Smooth Desktop](https://github.com/laroping/smooth-desktop), from which this program comes, and holds here as well. Where it says Smooth, it means the program.

This is the map: what the parts are, which rules hold them together, and the reasons that cannot be read from the code.

## Rules

1. **The taskbar can always be brought back.** Everything that touches it is written so that the program may die on the next line.
2. **Nothing runs when nothing happens.** The program sleeps in `GetMessageW`. There are no frames, no polling for things that can
   announce themselves, and what must be polled (processor load, for example) is polled only while it is on screen.
3. **What moves is moved by the compositor.** The program says where things should end up; Windows' own compositor gets them
   there, on its own thread and at the refresh rate of each screen. A busy program does not make a movement stutter.
4. **What can be decided without Windows is decided in `core`** and has tests.
5. **No guest code in other programs.** No injection, no hooks inside other processes, no changed system files.

## Crates

```
motion   springs; no dependencies            ┐
shapes   colours, palettes, rectangles       ├ MIT or Apache-2.0, usable on their own
compose  glass, text, small moving parts     ┘
core     settings, dates, search, parsers, which button belongs to which window
platform windows, keys, sound, media, network, notifications, taskbar, tray
shell    state, views, input, and the loop that ties them together
```

`compose` knows nothing about the shell, `platform` draws nothing, and `core` has no Windows in it.

## One screen

Each monitor has a pair of windows covering all of it:

- the **showing** window has no redirection bitmap, holds the tree of visuals and lets every click through;
- the **input** window is invisible and has a region cut to the islands and panels, so clicks elsewhere reach whatever is below.

One pair per screen, however many islands there are, is what makes a pill able to grow into a panel without any window being
resized. With *Floating panels* enabled, the same pair draws the panel separately and leaves the islands in place.
Neither window ever takes part in Alt+Tab, Win+Tab or “show desktop”.

That last one takes more than a style (`platform/lifted.rs`). Some windows do not let themselves be minimised, those of administrators for one, so Explorer also lifts
the desktop over everything, over windows that stay on top as well, and tells nobody. What can be heard is `EVENT_OBJECT_REORDER` from its process: the order of the windows
has changed. Then the bar looks whether the desktop lies over it, and goes back on top without taking the keyboard, which would lower the desktop again. For the same time,
windows under the desktop count as out of the way. Minimising the windows ourselves would keep the desktop down, but leave those of administrators standing on it.

Above the painted content come live window pictures from the window manager (`compose/thumbs.rs`).

## Two rows

The bar and the dock are two such pairs on the same screen (`Overlay`, with a `Row`), and neither knows of the other. All that has to be known of both is in `shell/rows.rs`: which row an island is in, where a
panel opens, and what the other row leaves of the screen. Panels, menus and the row itself are laid out in that rest, so nothing of one row ever lies on the other. The corners belong to the bar.

- `core/dock.rs` decides who is where. `bar.order` goes on naming every island, and the dock names those it has taken, so an older version still finds all of them, and without the dock they are back in their places.
- The dock is there as long as it has something to show on that screen. While something is dragged it stays, for its window has the pointer.
- Each row hides by its own rule. What is to be kept free is told for all four edges at once (`taskbar::Kept`): Windows has one work area for a screen, and whoever sets it for one row has to leave room for the other.
- The pill grows into Start only where the apps are in the same row. Otherwise Start opens at its own button.

**Arranging** (*Settings, Layout*). `core/picture.rs` turns the settings into a small screen with two strips and a box for each island, and a point in it back into a place. `core/arrange.rs` carries that out,
knows the ready-made ways, and has the part of the settings that is an arrangement, so one step back never touches anything else. The islands on the screen follow at once, and what is on the pointer counts
as one step when it is let go of. Islands off the screen wait in the middle of it: one that only passes there on its way to the other row is not hidden before it is let go of.

## Glass

A `Glass` is a backdrop, a tint, a rim, a shadow and content. All of them are tied by expressions to **five numbers in one property
set**: x, y, width, height, corner radius. The springs run on those numbers. The parts cannot drift apart while the shape
changes, because none of them has a size of its own.

Three backdrops: *live* (blurred windows behind, from the host backdrop brush), *wallpaper* (a blurred picture painted once, the
cheapest that still looks like glass) and *solid* (also used when Windows is told to show no transparency).

The live backdrop shows what is behind the *window*, never the glass below in the same window. So a menu, which opens over panels, has a second
blur between backdrop and tint that takes care of those (`Glass::over`).

## Movement

`motion` describes springs by angular frequency and damping, and keeps an exact model of each one that runs. When a movement is
interrupted, the model supplies the position and the velocity at that moment and the next spring starts from there. This avoids asking
the compositor, whose answer would be a frame old.

Measured, because the documentation says otherwise: what the Windows spring animation calls `Period` is `1/ω`, not the time of one
oscillation.

Three things move on layers of their own, so that they never have to know about each other:

- An island sits in a *carrier* (`compose/play.rs`) that takes it over the edge of the screen and back. All islands set out from the pointer: the delay grows
  with the distance to it, and what is close starts smaller and is damped less, so it swings further. That is why the bar looks fullest where the
  pointer is. A carrier that is called back halfway turns around where it is.
- An app icon is two visuals. The outer one glides along the bar and grows under the pointer, by an expression; the inner one is squashed by a click
  and hops.
- The highlight of a button is squeezed, and a round light clipped to the button spreads from the click. It is thrown away afterwards.

To put a moving value somewhere *at once*, start an animation of a millisecond (`glass::put`). Stopping the old one and setting the value looks right
and is wrong now and then: the compositor skips a value it believes to be there already, and does not know where an animation has left it.
For the same reason a spring from a value to the same value is not started at all.

If Windows is set to show no animations, values jump and only short fades remain.

## Painting

A view is a function `fn(&mut Ui)`. It draws itself and, in the same pass, records what it is made of: clickable spots with their action and
accessible name, and things that must move (progress, wave, caret, running text). The record is then used for hit
testing, keyboard focus, hover frames and screen readers. There is no tree of widgets that could disagree with the picture.

Everything that changes has a topic (a bit). A message sets bits, and a surface repaints if it cares about one of them. Long lists are
painted in strips, only near what is visible.

Direct2D draws into composition surfaces. The device is WARP, Windows' software rasteriser: the pictures are small and
rarely change, and on the computer this was written on the driver of a hardware device alone took the program from 31 to 110 MB. The blur, the springs and the blending are done by
the compositor on the graphics card either way. The device can be lost at any time, so everything on it can be rebuilt.

Icons are taken straight from the files they are in. The usual way, `IShellItemImageFactory`, leaves every icon it has touched in a list of the shell's, at
256×256 and for as long as the process lives, which made 48 MB for some 230 apps.

## The loop

```
wait → window procedures write events into a queue → events and messages from
threads change the state and set topics → repaint what cares → publish names
for screen readers → wait
```

A window procedure only writes down what happened. Nothing re-enters the program halfway through a change, which is what makes one
mutable `App` possible without locks.

Four things learned the hard way:

- wait in `GetMessageW` with a timer, not in `MsgWaitForMultipleObjects`: the compositor sends out changes from inside `GetMessageW`;
- `GetMessageW` handles *sent* messages without returning, so an event written down there is followed by a posted one;
- the dispatcher queue controller must live as long as its thread;
- do not touch the compositor in a tick that changes nothing, because every touch makes it draw a frame.

Slow work (files, network, icons, sound, media) lives on other threads and answers with messages.

## Keys

The low-level keyboard hook has a thread to itself and only runs a small state machine (`platform/keys.rs`, tested key by key). If the hook did
not return within the time Windows allows, it would be removed without notice, so nothing else may happen there. The machine also compares
its idea of the held keys with the real one, since key releases disappear behind the lock screen and administrator prompts. And a release always
goes where its press went: if Windows saw Ctrl go down and not come up, it would stay down for every program.

While something that runs as administrator is in front, Windows calls no hook of a program without those rights, and its own Start opens. There is a helper for that
(`--keys-install`), which needs an administrator once. Without it `core/stand_in.rs` steps in: when Start of Windows comes to the front it is sent Esc, and once it is gone ours opens. Measured
on Windows 11: nobody can take the keyboard from that Start while it is opening, so ours has to wait for it to close, 40 to 140 ms; a key sent in the first moments is lost, so Esc is sent again
every 60 ms, four times at most. If it stays, it is left alone. With the taskbar of Windows in use nothing of this happens: there it may have been opened with a click.

## Handing on the keyboard

Start needs the keyboard, so its window is the one in front when something is launched from it. Windows lets a program we start take over from there,
but takes that right back at the next key, and the release of Enter is one. A browser that is running already never had it. The new window would then
lie on top without the keyboard. So whoever starts something says so (`App::expect`), and the first window that is new, or that flashes because it may
not come forward, is brought to the front by us. If the keyboard has moved on in the meantime, nothing happens. If no window comes, the keyboard
goes back to where it was before Start.

## What was copied

`core/stash.rs` keeps the list, `shell/clips.rs` does everything with it. Pictures are saved the way they were copied, each in a folder
of its own, so that the file can have a name that says something wherever it is dragged to. The folder is named after the
picture, so the same one is never there twice. There is room for 60 pictures and 150 other things; what is kept for good does not count.

Pasting is a short wait rather than an action. The thing goes on the clipboard, the window from before gets the keyboard back, and Ctrl+V is only
pressed once that window has had it for a moment and *every key is up*. An Enter still held down would repeat in the other window, and in a chat that
sends the message. If the window does not come, or runs as administrator, it stays with copying, and the pill says so.

A picture counts as a screenshot if it comes from a program that takes them, or right after the keys for one. It then flies from
the pointer to its place in the pill. While the editor of the Snipping Tool is in front, each stroke copies the picture again;
only the last version is worth keeping, so it replaces the one before.

Windows runs a drag in a loop of its own until the button is let go. That loop has a thread for itself (`shell/take.rs`), which borrows the state of the
mouse from ours, or the bar would stand still for as long. Only copying is offered, so no program can take the file out of the list.
The picture on the pointer is ours: Windows draws one only over programs that ask for it, and none on the way there. It leans back from the way it
goes, and a screenshot that nobody took flies back into the pill.

## Taskbar

1. `hide` writes the current state of the taskbar to `taskbar.txt`, then sets it to hide itself and hides its windows. While the file
   exists there is something to put back.
2. The guard process waits for the main one to end, for whatever reason, and puts it back. It is started by an intermediate process that ends at once,
   so it does not belong to the process tree of the main one and “End process tree” does not reach it.
   If Explorer is down at that moment, the guard keeps trying for ten minutes.
3. If both die, the next start (or `smooth-desktop --restore`) finds the file.
4. If Explorer restarts, it broadcasts `TaskbarCreated`. The new taskbar is hidden again.

Whoever asks Explorer for something waits for its answer. That is what the thread `taskbar` is for: the interface only ever leaves a
request there and goes on, even if Explorer never answers. On the way out it waits two seconds, and leaves the rest to the guard.

The bar reserves its strip as an ordinary app bar, so maximised windows end above it. A bar that hides by itself reserves nothing.
A second copy of the program (`--strip`, gone at once) says where the strip is: Windows hands the rectangle over in shared memory, but only
between two processes, and the first `Shell_TrayWnd` it finds is our own.

## Hiding

What a screen shows of the bar is one of four things (`Side` in `shell/overlay.rs`): all of it, only the pill, only a panel in the middle
of the screen, or nothing. A pure function decides, from whether the bar is unwanted there (a full-screen window, the setting, a window that
reaches it), whether the pointer called it back, whether something of it is open, and whether the pill has something to say.

- The islands are one row in the middle of the screen. A pill that comes out alone takes the middle itself, and slides to its place in the row
  if the rest of the bar follows.
- With nothing to show, the window is hidden too, so the system can hand the screen to a video or a game directly.
- The input window keeps a thread of two pixels along the edge. Touching it lights up the place at once, and 30 ms later the bar comes out
  from there. It leaves once the pointer is 80 units away.
- What is full screen has the edge to itself, without the thread. A video has buttons down there, and in many games the pointer wanders about
  unseen while the mouse turns the view.
- The space between an island and the edge belongs to the island. The pointer that called the bar is right there, so it already points at something,
  and the edge is easy to hit.
- To notice windows that come close, Smooth listens to the end of every move, and to changes of place only from the thread of the window in
  front: listened to globally, they are reported for everything that moves, the pointer included. A look every two seconds catches the rest.

## Moving windows

A preview dragged out of the bar becomes a card of its own (`Overlay::haul`). It follows the pointer without a spring, on every
screen it touches, so between two screens each shows its part. The outline is where the window will go; no outline means that
letting go changes nothing: over the bar, over the place the preview came from, or on the same screen for a maximised window.

`wins::landing` works that out from the window as it is now, and `wins::move_to` does it. An ordinary window keeps its size,
corrected for the scale of the other screen, and its invisible edges do not count. A maximised one has to be restored first:
Windows keeps it on its screen otherwise. Everything is posted, never sent, so a program that hangs cannot take the bar with it.

The live picture is moved, not registered again, or it would blink with every step of the mouse.

## Notification-area icons

Programs send their icons to the window of class `Shell_TrayWnd`. Smooth has one of the same name in front of Explorer's, reads each request, and
passes it on unchanged, so Explorer stays up to date and takes over without a gap when Smooth ends. The layout of those requests is
not documented by Microsoft; the notes of the [ManagedShell](https://github.com/cairoshell/ManagedShell) project (Apache-2.0) were the source.
The parser accepts any bytes without panicking.

## Agents and faces

The agents of T3 Code come from its database, `userdata/statev2.sqlite`. It is opened read-only and only for the length of one query (3 ms on a
database of 1.2 GB), because T3 Code replaces the file when it tidies up, and only after its write-ahead log has changed. The query asks for
titles and states, never for messages. `core/agents.rs` decides what they mean, by the rules T3 Code applies itself. A database this does not
understand is the same as none.

Windows gives other programs the words of a notification but not its picture. That is in the original text, which Windows keeps in
`wpndatabase.db`; it is opened read-only, with the SQLite that comes with Windows, and only when there is a new notification. If that ever stops working, the icon of the app
is shown instead.

The same text can say where a click leads. An address that anybody can open is opened; what only the sender understands is not guessed at, and the app
comes forward instead. A message never puts a window away, as a click on the icon does.

## Agents that tell

T3 Code has a database to look into. Hermes Agent, Claude Code and Codex are asked to tell, each through its own system of plugins, and all of them say the same few things: who, which session,
how it stands (`idle`, `working`, `question`, `approval`, `done`, `failed`, `over`), the turn, the model, the class of an error, the process, the window and the file it writes into. What was
asked, answered or run is in many of their events, and is dropped by whoever reads the event first. `core/told.rs` translates and keeps the list, `core/connect.rs` has the files for each
program, `shell/connect.rs` hands them over. It is in memory and nowhere else.

- **The way.** A `WM_COPYDATA` to the window of the bar. Hermes sends it from a thread of its own (`integrations/hermes`). The others start `--agent <who>`, which reads the event, sends one
  message and ends, in about 20 ms. Where no bar runs, nothing happens. No agent ever waits for this, or hears that something went wrong.
- **Connecting** is a click, and their own programs do it: `hermes plugins enable`, `claude plugin install`, `codex plugin add`. Nobody else writes into their settings. *Disconnect* takes it
  back, and so does removing this program. What runs already may still have the plugin in memory: that of Hermes falls silent when its files are gone, and the bar listens to none of them any more.
- **Hermes** has a home for every profile, so each gets the plugin. A profile that is new gets it at the next start, one where somebody has thrown it out does not. Only events that watch are
  used, never one that decides: a fault there would stop the turn. Reviews that Hermes starts by itself, and helpers, go by the name of the session too and are left out.
- **Claude Code** takes none of the hooks when there is one it does not know, so the list follows its version. The oldest that was tried is 2.1.220.
- **Codex** hands a hook to `cmd` or to PowerShell, and only `cmd --% /d /c …` is read alike by both. PowerShell takes a second to start, so there is no hook after every tool. Codex asks once
  whether the hooks may run. Its answer stays in its settings when the plugin is gone. The oldest that was tried is 0.172.0.

Some things nobody tells:

- *That a permission was given.* The command may then run for an hour. When the window comes to the front somebody has seen the question, and it is not said any longer that the agent waits.
- *That a turn was stopped.* Claude Code tells it since 2.1.335, Codex does not tell of a limit. Who is at work writes into the file of the session, so every six minutes without a word the bar
  looks how large that is, without opening it. The same size twice, and it is not at work any more. The time of the last change would not do: Codex keeps the file open, and Windows does not
  move the time before it is closed.
- *Which window.* For a process at a console Windows knows the window, or the terminal around it. One process of Codex works for all of its windows. When somebody has just typed into one of
  several, it is that one, and otherwise the bar does not guess. In a terminal with several tabs it is the window, not the tab.

**The panel** (`views/agents.rs`) lists them by how much they matter (`agents::listed`). Since when somebody is at work is counted from the first word about it, not read anywhere, so nobody knows it of a thread
of T3 Code that was there before the bar. What is over leaves after twelve hours, or with *Clear finished*. No clock runs for the times in it: they are painted with the minute, while the panel is open.

A click leads to that window, for Hermes to the session (`hermes://open/<session>?profile=<name>`). An app that sends its own message about the same thing is not repeated for five seconds.

**What is used of the plans** (`core/limits.rs`, `shell/limits.rs`, `views/limits.rs`) is asked of the programs: `get_usage` of Claude Code, `account/rateLimits/read` of Codex's app server, `agy usage --json`.
None of them asks a model for that. Codex also writes its limits into its sessions, but those are full of what was said, so they stay closed. It happens when the panel opens and the last answers are older than
five minutes, or one of them failed. While it stays open the file of Hermes Agent (below) is read once a minute and the programs are asked every five; no clock runs for it once it is closed. Each has 40 seconds, and is ended with all it has started if it takes longer. The answers are only in memory.

- *No limits* and *cannot say* are not the same. Who pays by use, or has not signed in, has no line. Claude Code says that there are limits and gives none when it could not reach who counts: then the last ones stay.
- The accounts of Hermes Agent come from a file, `usage-limits.json`, that a plugin in its app keeps in its own data folder (`%APPDATA%\Hermes\plugin-files\data\<plugin>`). Any plugin may write one: `format` is `usage-limits`, `version` 1, `at` the time in seconds since 1970, and each of `accounts` has `provider`, `name`, `account` and `windows` of `minutes`, `used` (of a hundred) and `resets`. The newest counts, and none that is older than an hour; after ten minutes the time is shown with it. The account that Claude Code or Codex has told of itself is left out: the one whose windows start over within two minutes of theirs, and of several such the one that is used as much. Accounts that were begun together start over together. If the file is newer than what the program has said, its numbers are shown for that account.
- It is the account each program is signed in with. With a key in `ANTHROPIC_AUTH_TOKEN` Claude Code uses no plan, and says so.

## The order of all apps

`core/listing.rs` puts them in order and says what letter each stands under. Use is what the screen time already knows, over thirty days. It changes all the time, so it is only looked at when Start opens, and
nothing moves away from under the pointer.

Windows does not say when an app came. For a program it is when its shortcut in the Start menu was made, for a game of Steam when its folder was, and for a package when Windows made the folder for its settings:
the one it runs from is another one after each update. Whoever nobody knows it of comes last, by name.

## Uninstalling

Windows has a list of apps and a list of uninstallers, and nothing that ties one to the other. `core/removal.rs` does, by the name without its
version, the program the entry shows as its icon, and the folder. A folder that holds several entries proves nothing, and two entries that fit equally
well are none. Then, and for everything without an entry, the menu leads to *Installed apps* in the settings of Windows.

Packages are removed by Windows directly, games by Steam, and the rest by their own uninstaller. Quite a few of those ask nothing, so Smooth does, and
names what the entry says: “Git”, not the “Git Bash” that was clicked. As uninstallers copy themselves elsewhere and end at once, the end of the
process means nothing. An app counts as gone when its entry is, and only then do its pins go.

## Beside Smooth Desktop

Both programs write the same kind of entries into the registry and look for their windows by class. So everything that names one of them is in
`core/identity.rs`: files, tasks, the folder in Program Files, the names the file manager and the task manager go by. An entry that starts a program of Smooth
Desktop is somebody else's, like that of any other program: it is neither replaced nor removed.

`shell/origin.rs` runs before anything is taken from Windows. If Smooth Desktop is there it asks, ends it the way `--quit` does, and then waits for its guard as well.
That guard brings the taskbar back for as long as it finds it hidden, and cannot know that somebody else hides it now.

## File Pilot and RustWTM

They are programs of other people, and stay that: not bundled, not changed, only found, offered and started. `core/guests.rs` has what can be decided without Windows,
`platform/guests.rs` finds and starts them, `shell/guests.rs` puts them in the place of our own file manager and task manager.

`--files` and `--tasks` are always ours. What opens a folder for somebody uses `--open-files` and `--open-tasks`, which look at the settings and at what is installed when
they are started, and not when the entry in the registry was written. So a program that was removed leaves no folder that does not open. If the other program cannot be
started, or ends badly within three seconds, ours opens instead. RustWTM ends with 0 when it hands over to its open window, and anything else is a failure. What the
numbers of File Pilot mean is written down nowhere, so with it only a crash counts. The wait is never on the thread of the bar.

File Pilot takes a folder and nothing else. "Show in folder" opens the folder without selecting the file, and places that are no folders (This PC, the Recycle Bin, phones)
go to Explorer. That uses the verb `explore`, since `open` would be asked of whoever opens folders, which is us; a mutex ends it should Explorer ask us all the same.

`taskmgr.exe` can only be redirected to one program. RustWTM does that itself when it is told to, so our entry goes while RustWTM is the one to use, and the settings say
where to switch it on. Ctrl+Shift+Esc needs none of this: the bar has that key.

Nothing is installed without a click. The terms of File Pilot do not allow handing it on, so winget fetches it, or its page opens where there is no winget. RustWTM is not in
winget: its installer comes from its latest release, has to match the SHA-256 sum that GitHub gives, and stays open without the right to write until the installer of
Windows is done, so that nobody can change it after it was checked.

RustWTM updates itself. File Pilot does not yet, so the look for our own updates also reads the list of its versions in winget, and says once that there is a new one. The
day File Pilot does this itself, `look_for_news` can go.

## Updating

`shell/update.rs` does it, `core/release.rs` reads what GitHub says. The program looks a minute after it starts and every six hours, unless *Auto-update* is off.

A release counts if it is neither a draft nor a preview, its number is higher, and it has a file `sixmonthpeek-desktop.exe` in this repository with a
SHA-256 sum. The sum is the one GitHub works out for every uploaded file, and nothing is run before it matches. It guards against a broken download, not
against somebody who can publish releases here; that would take a signature.

A running program cannot be overwritten, but it can be renamed. So:

1. The download goes next to the program as `sixmonthpeek-desktop.new.exe`, and has to answer `--version` with `Sixmonthpeek Desktop x.y.z`, the version it was announced as.
   A file for another processor, or one that a virus scanner took away, fails here, while nothing has changed yet.
2. It waits there until nobody has touched the computer for two minutes, and nothing covers a screen, no panel is open and no timer runs. The bar is gone for a moment
   while the versions change places, and nobody should have to see that.
3. The program is renamed to `sixmonthpeek-desktop.old.exe`, the new one to `sixmonthpeek-desktop.exe`. Open windows of the explorer go on in the old version; if one of them still
   keeps the file from the time before, that one steps aside as `old2`, `old3`…
4. `sixmonthpeek-desktop.old.exe --handover` waits for the running copy to end, starts the new one and watches it for 20 seconds. If it ends badly or has no
   windows by then, the names are changed back and the old version starts. The version that failed is remembered and not tried again.
5. The new copy deletes the old files once that is over.

So two things have to stay as they are, because older versions rely on them: the name of the file in a release, and the answer to `--version`.

## Files

In `%LOCALAPPDATA%\Sixmonthpeek Desktop` (or the folder in `SMOOTH_HOME`):

| | |
|---|---|
| `config.toml` | settings; a wrong value falls back alone, an unreadable file is kept as `config.broken.toml` |
| `todos.json`, `events.json`, `stash.json`, `screen.json` | your data |
| `stash` | the pictures that were copied |
| `taskbar.txt` | there only while the taskbar is hidden |
| `update.json` | which version ran last, and one that did not start and was taken back |
| `guests.json` | the version of File Pilot that was last said to be out |
| `crash.txt` | the last panic, if there was one; it is not sent anywhere |

Every file is written next to the old one and then swapped in, so a power cut leaves either the old or the new version.

## Trying things

- `smooth-desktop --try` starts beside the taskbar and takes no keys.
- `smooth-desktop --render <view> out.png [light] [pl] [scale=1.5] [wall=picture.jpg]` paints one view with made-up data and no window: `bar`, `home`,
  `month`, `notes`, `start`, `search`, `find`, `find-results`, `clips`, `clips-pictures`, `shot`, `quick`, `wifi`, `sound`, `weather`, `switcher`, `settings-look`, `settings-about`, `pill-timer`…
- `smooth-desktop --render layers <folder> <view>…` takes views apart: the content without the glass, icons on their own, and `layers.json` with where it all goes.
  Views can have a value there, such as `pill-volume:0.4` or `search:timer 10`. The pictures of the README are put together from these.
- `SMOOTH_HOME` is the data folder. Two copies with different folders can run at once.
- `SMOOTH_SCREEN=1` uses that monitor only, counted from 0; `1,2` uses both. `SMOOTH_TEST=1` is for automatic checks: the program takes neither the focus nor the clipboard.
- `SMOOTH_GUESTS` is a folder where `FPilot.exe` and `rustwtm.exe` are looked for, and nowhere else. With an empty one neither is installed. Together with `SMOOTH_TEST` the
  card that offers them comes up, and its buttons install nothing.
- `cargo run -p smooth-platform --example probe -- <part>` prints what the platform layer sees.

## Left out on purpose

- An assistant to chat with: not before 1.0. It needs keys, a renderer for answers, and a good reason to be in a shell.
- Updates in the middle of something: they wait until nobody is there.
- Replacing Win+Tab and virtual desktops: Windows has no public interface for them.

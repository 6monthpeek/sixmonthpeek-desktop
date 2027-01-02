# How it should look

What everybody who draws something here goes by. How the program works is in [docs/DESIGN.md](docs/DESIGN.md).

## For whom, and after what

Somebody at a large desk with one or two screens, a mouse and a keyboard, who keeps several AI agents at work and looks up at the bar to see how they are.

- **It looks like Smooth Desktop.** Glass, round ends, one accent colour, light and dark. New things take what is there before they bring anything of their own.
- **The reference is [Microsoft Fluent 2](https://fluent2.microsoft.design/layout)**, because this stands on Windows 11 beside its own surfaces and uses its fonts and signs. It decides where this
  page and the program say nothing. No second system is mixed in.
- **It is calm.** Nothing moves, blinks or turns while nothing happens. That is also what keeps it free when it rests.

## Sizes

All of them in units of 1/96 inch, before the scale of the screen. The smallest screen to work on is 1280 × 720 of them (4K at 300%).

| What | Size |
|---|---|
| Island / pill / place of an app | 40 / 46 / 42 |
| Between islands, and to the edge of the screen | 8 |
| Inside a panel, at its edges | 18 (menus and small panels 8 to 16) |
| Width of a panel | 340 to 456; settings 880 × 620, of which 216 for the pages |
| Quick settings | 360; wide tile 54, slider 34, small tile 56, row of icons 36 |
| A line that only says that there is no answer yet | 28 |
| A line in a list | 36 with one text, 46 to 62 with two |
| A row of the settings | 50, with a second text 62 |
| A button | 32 to 36 high; with only a sign 28 × 28 |
| What can be clicked, for anything new | at least 24 × 24 |

Space comes in steps of 2 up to 12, and in steps of 4 or 6 above. Texts in a row share a left edge, times and numbers a right one.

**Corners:** glass 24 to 28, menus 18, cards 16, rows 12 to 14, signs in a box 10. Something inside something else is less round than that. Whoever likes corners less round sets that for all at once
(`painter::rounded`), so no corner is painted past it.

## Words

Segoe UI Variable, or what the user has chosen. Two weights: 400, and 600 for what matters.

| Size | For |
|---|---|
| 26 to 30 | the one number of a panel |
| 15 | the title of a panel |
| 13.5 | the bar |
| 13 | names, buttons, whatever is read first |
| 12 to 12.5 | what belongs to it |
| 11.5 | times and other small things beside it |

- Every text goes through `tr("…")` and is there in all fifteen languages. German, Hungarian and Russian are the long ones: look at one of them before it is done.
- A text that does not fit ends in "…". One that says nothing any more when it is cut, such as the name of a model, is left out.

## Colours

Only those of `Palette`: `text`, `dim` for what belongs to it, `faint` for what need not be read, `accent` for what is on or chosen, `good`, `warn`, `bad`. No colour is written down in a view.

- Text has a contrast of 4.5 : 1 with what is behind it, signs 3 : 1, measured in the finished picture (`--render`), in light as well as in dark.
- `warn` and `bad` are made for signs. Small words in them take 45% of the ink of the text on light glass (`views/agents.rs`, `ink`).
- A brand theme (`core/brands.rs`) changes the accent, the ground of the dark glass and the corners, and nothing else. Its colour is lightened until it can be read on that ground, which a test checks. Two that share a colour have to differ in both of the others. No logos, and the settings say that they are not made by the brands.
- **A colour never says anything alone.** Each state of an agent has a shape and a word as well.

## States

| | |
|---|---|
| Under the pointer | `glow`, in the shape of what is clicked. Apps grow; where animations are off in Windows they get twice that `glow`, so that none is ever without an answer |
| With the keyboard | a ring around the same shape |
| On, chosen | `accent`, or `raised` in a row of choices |
| Cannot be used | not there; if it has to be, 35% of its colour, and no light |
| Nothing to show | a sign, what is missing, and what to do about it, with a button if there is one thing to do |
| Dragged | it follows the pointer, the others make room, and Esc puts it back |

## For everybody

- All that the mouse does goes by keyboard. What is dragged can also be moved with Ctrl and the arrows, or from its menu.
- A screen reader hears a name, and what it says at the moment. A picture without words has a tip.
- With *Animation effects* off in Windows, things are there at once.
- What cannot be undone asks first. What is arranged can be taken back, step by step.

## The two rows

- The bar is always there. The dock is a second row at another edge, there from the start with the apps in it, and gone when its last island leaves or somebody does not want it. They are never at the same edge.
- An island is in one of them. Its panel opens there. Nothing of one row ever lies on the other.
- The corners belong to the bar. The dock ends before it.

## Where panels stand

- **All of a row begin at the same distance from it:** 10, or 16 where the apps grow under the pointer (`layout::clear`).
- **Start stands in the middle of the screen**, and so of a dock in the middle, and not at its button, unless somebody wants that. Apps in a corner have it there.
- Panels of islands at an end of the screen share the edge of that end. All others are in the middle above what opened them.
- New installations have panels beside the bar, which stays as it is under them. Growing out of the island is the other choice (*Floating panels*).

## How large things are

- The bar, the dock and the panels each have a size (`core/sizes.rs`), and a panel may have one of its own: a right click on it, where nothing else is to be had from one. The quick search has its own in the settings.
- A view draws in its usual units and knows nothing of that. `surface.rs` draws the page larger or smaller and `Out::scale` turns what it has declared into units of the row, so what is seen is what is hit.
- A panel is never larger than what the two rows leave of the screen.

## The page to arrange them

- The picture shows the screen as it is, with the real wallpaper, the time and the apps. It stays while the rows under it scroll.
- An island goes where it is let go of, and the real one with it, at once. In the middle of the screen it is hidden.
- A place where nothing is yet has a dashed outline and says what happens there.

## Lists of apps

- One below the other, so that the eye goes straight down. The pictures stand under those of the pins, the letter to the left of them is said once.
- To the right is what put it there: how long, since when. By name there is nothing to say, so nothing is there.

## Agents

- Who waits for you comes first, whoever has waited longest at the top; then what failed, what is at work, what is done.
- One line each: who and since when, below it what it does and with what. Those that wait stand on a tint.
- Never a word of what it is about. The bar does not know it.
- In front of a model stands the sign of who makes it (13), and in front of a plan that of who sells it (16): `core/makers.rs`. In the ink of the text, never in their own colours, which would outshine what calls. Of whom nobody is sure there is none. It stays where the name of the model does not fit, and a screen reader hears who it is.
- Below them is what is left of the plans, by program, and an account is there once: until its program has answered, what Hermes Agent knows of it stands in its place. **Always what is left, never what is used**, and the heading says so: Hermes Agent shows the same accounts that way, and two numbers for one thing look like a mistake. A line for each, the hours to the left and the week to the right, so that the same stands under the same; a month goes below the week. The number is always there; from 45% down it and its bar are in `warn`, from 20% in `bad`, as there. Beyond a day the date is given, not the day of the week.
- When it starts over is said as short as it can be: the time within a day, the day after that. A screen reader hears both.

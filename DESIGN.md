---
version: alpha
name: Marimba
description: Dark, neutral, dense workspace where colour means something needs you.
colors:
  primary: "#6ccdea"
  on-primary: "#0c1316"
  surface: "#101010"
  surface-raised: "#191919"
  surface-selected: "#222222"
  surface-overlay: "#2c2c2c"
  line: "#272727"
  border: "#3a3a3a"
  on-surface: "#f4f4f4"
  on-surface-secondary: "#b9b9b9"
  on-surface-muted: "#8f8f8f"
  on-surface-faint: "#808080"
  added: "#86cf9b"
  added-surface: "#15241a"
  added-mark: "#4f9d68"
  removed: "#f7958b"
  removed-surface: "#301b1a"
  removed-mark: "#c2574d"
  unchanged-mark: "#4a4a4a"
  code-name: "#ffffff"
  code-keyword: "#a8a8a8"
  code-literal: "#cdbf9c"
typography:
  message:
    fontFamily: Special Gothic
    fontSize: 16px
    fontWeight: 600
    lineHeight: 24px
  body:
    fontFamily: Special Gothic
    fontSize: 15.5px
    fontWeight: 400
    lineHeight: 24px
  ui:
    fontFamily: Special Gothic
    fontSize: 14.5px
    fontWeight: 400
    lineHeight: 20px
  ui-strong:
    fontFamily: Special Gothic
    fontSize: 14.5px
    fontWeight: 600
    lineHeight: 20px
  label:
    fontFamily: Special Gothic
    fontSize: 13px
    fontWeight: 400
    lineHeight: 20px
  micro:
    fontFamily: Special Gothic
    fontSize: 11px
    fontWeight: 400
    lineHeight: 13px
  code:
    fontFamily: M PLUS 1 Code
    fontSize: 13px
    fontWeight: 400
    lineHeight: 20px
rounded:
  sm: 4px
  md: 6px
spacing:
  xs: 4px
  sm: 8px
  md: 16px
  lg: 28px
components:
  title-bar:
    height: 46px
  button-primary:
    backgroundColor: "{colors.primary}"
    textColor: "{colors.on-primary}"
    typography: "{typography.ui-strong}"
    rounded: "{rounded.sm}"
    height: 30px
  button-secondary:
    textColor: "{colors.on-surface}"
    typography: "{typography.ui}"
    rounded: "{rounded.sm}"
    height: 30px
  list-row:
    textColor: "{colors.on-surface-secondary}"
    typography: "{typography.ui}"
    rounded: "{rounded.sm}"
    height: 30px
  list-row-selected:
    backgroundColor: "{colors.surface-selected}"
    textColor: "{colors.on-surface}"
    typography: "{typography.ui-strong}"
  message-box:
    backgroundColor: "{colors.surface-raised}"
    rounded: "{rounded.md}"
  menu:
    backgroundColor: "{colors.surface-overlay}"
    textColor: "{colors.on-surface}"
    rounded: "{rounded.md}"
  diff-line-added:
    backgroundColor: "{colors.added-surface}"
    textColor: "{colors.added}"
    typography: "{typography.code}"
  diff-line-removed:
    backgroundColor: "{colors.removed-surface}"
    textColor: "{colors.removed}"
    typography: "{typography.code}"
omitted:
  - section: motion
    reason: Timing and easing are left to implementation.
---

# Marimba design system

This file sets the look of the app and the few rules every screen follows. It leaves interaction details to implementation. For what the app does, see [PRD.md](PRD.md).

The values above are exact. The [mocks](#mocks) show them in use, but they are examples and not specs to copy pixel for pixel.

![The workspace: sessions, checkpoints, conversation and change map](docs/design/workspace.png)

## Overview

Marimba is for software engineers who run several coding agents at once. It should feel quiet, dense and quick, and familiar to someone coming from an editor or a terminal.

Five rules matter more than anything else here:

1. **Colour means something needs you.** Everything else is neutral. Green and red appear only for added and removed code.
2. **The conversation always stays.** Every other column can be hidden, and its title bar button never moves, so it's easy to bring back.
3. **Code changes start closed.** The change map shows what changed at a glance and opens the full diff.
4. **Actions live on the thing they affect.** Right-click a file to open it in an editor, and restore a checkpoint from its own row. Don't collect actions in a global bar.
5. **Use conventions developers already know.** If something needs a legend, redesign it.

## Colors

The app is dark. A light theme hasn't been designed.

- **Primary** marks what is waiting on the user: an approval, a session to review, the button that answers a request. Don't use it for decoration, links or ordinary buttons. A screen with nothing waiting has no primary colour on it.
- **Surfaces** step up in lightness: `surface` for the app, `surface-raised` for the message box, `surface-selected` for selected and hovered rows, `surface-overlay` for menus and tooltips.
- **Text** has four levels. Use `on-surface` for titles and selected items, `on-surface-secondary` for reading text, and `on-surface-muted` for supporting details, except on menus and tooltips, where it's too dim. Use `on-surface-faint` only on `surface`, for diff line numbers and checkpoints that have been undone.
- **Added and removed** each have three values: text, line background, and a stronger mark for the change map.
- **Code** is nearly neutral, so that added and removed lines stand out more than syntax.

Text needs a contrast of at least 4.5:1 against what it sits on.

## Typography

[Special Gothic](https://fonts.google.com/specimen/Special+Gothic) is for the interface and [M PLUS 1 Code](https://fonts.google.com/specimen/M+PLUS+1+Code) is for code. Both use the Open Font License.

- **message:** what the user asked. It's bolder than the reply, so past requests are easy to scan.
- **body:** what the agent said.
- **ui** and **ui-strong:** rows, buttons, menus, column titles.
- **label:** status, times, group names, usage.
- **micro:** file names in the change map only.
- **code:** diffs, line counts, commands.

Code inside a sentence is about 0.92 times the size of the text around it. Use the code font only for code, paths, commands, branches and line counts.

## Layout

A title bar runs across the top, with columns below it. From left to right:

| Column | Shows | At first | Width in the mocks |
|---|---|---|---|
| Sessions | Every session, grouped by repo, and usage left per provider | Open | 240px |
| Checkpoints | One row per turn, numbered to match the conversation | Open | 248px |
| Conversation | Requests, replies, approvals and the message box | Always open | The rest, with text up to 780px wide |
| Changes | Diffs for the selected checkpoint | Closed | 490px |
| Change map | A tiny outline of each changed file | Open | 66px |

Selecting a checkpoint updates the conversation, the changes and the map together.

Keep rows on one line and about 30px high. Separate areas with a 1px `line` and space, not with cards.

## Elevation & Depth

The app is flat. Depth comes from surface lightness and 1px lines. Only things that float above the page, such as menus and tooltips, have a shadow: `0 10px 28px rgba(0, 0, 0, .5)`.

## Shapes

Use `sm` for buttons and rows, and `md` for the message box and menus. Columns and diffs have square corners.

## Voice & Content Strategy

- Use sentence case everywhere.
- Name buttons with the action: "Restore", "Undo restore", "Show changes".
- Say what happened in plain words, and what happens next: "Restored to checkpoint 5. Checkpoints 6 to 9 stay in the list until you send a new message."
- Use one name for each thing: session, checkpoint, changes, change map.

## Components

- **Buttons:** one primary button at most in each request. Secondary buttons have a 1px `border` outline, and the quietest option is plain text.
- **Lists:** the title is on the left and one short status is on the right. The status is `on-surface-muted`, or `primary` when it needs the user.
- **Approvals:** these sit on top of the message box, so the answer is where the user is already typing.
- **Agent activity:** each step is one line with a verb, a target and a result. Files are links that show their changes.
- **Change map:** one short bar per line of the diff, indented like the code, using the three `mark` colours.

## Do's and Don'ts

- Do show when a hidden column needs the user, such as a dot on its title bar button.
- Do make destructive steps reversible, and say so on screen.
- Do support the keyboard, visible focus and reduced motion.
- Do keep the app still when nothing is happening. The PRD asks for almost no resource use when idle.
- Don't add a colour, font, size or radius outside this file. Add it here first, in the same change.
- Don't use colour alone to carry meaning. Diffs also have + and −, and statuses have words.
- Don't use gradients, glows or decorative icons.

## Mocks

The sessions, code and numbers in these are made up.

| Mock | Shows |
|---|---|
| [Workspace](docs/design/workspace.png) | The default view, with an approval waiting |
| [Changes open](docs/design/changes-open.png) | Reviewing the diff for a checkpoint |
| [Checkpoint restored](docs/design/checkpoint-restored.png) | After going back to an earlier turn |
| [File menu](docs/design/file-menu.png) | Right-clicking a file in the conversation |
| [Conversation only](docs/design/conversation-only.png) | Every other column hidden |

## Left to implementation

Decide these while building, and add a rule here only if other screens need to follow it:

- Animation, keyboard shortcuts and exact menu items
- Loading, empty and error states
- Which columns give way when the window is narrow
- Where commit, push and pull request actions go. The PRD requires them, but no mock shows them yet.

## Keeping this accurate

The app's theme is generated from the colours and sizes at the top of this file when it builds, so there's only one place to change them. Fonts, and component values that point to another value, such as `{colors.primary}`, aren't generated yet. If a screen and this file disagree, fix one of them in the same change.

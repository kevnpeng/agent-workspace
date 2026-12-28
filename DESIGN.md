---
version: alpha
name: Marimba
description: Slate workspace in light and dark, with Atom One's colours, where lavender means something needs you.
colors:
  primary: "#d9a0ea"
  on-primary: "#2b1433"
  primary-surface: "#464353"
  surface: "#282c34"
  surface-sidebar: "#21252b"
  surface-panel: "#2e333d"
  surface-raised: "#343a45"
  surface-selected: "#3d4450"
  line: "#3a404b"
  border: "#5a6270"
  on-surface: "#e3e6eb"
  on-surface-secondary: "#bcc2cd"
  on-surface-muted: "#a0a7b4"
  failed: "#f59aa1"
  added: "#a5d08a"
  added-surface: "#33423a"
  added-mark: "#7fa968"
  removed: "#f7a9af"
  removed-surface: "#4a343c"
  removed-mark: "#c9656e"
  unchanged-mark: "#676d79"
  code-keyword: "#d59be6"
  code-string: "#a5d08a"
  code-number: "#dfae7e"
  code-function: "#7cbcf3"
  light-primary: "#8f2490"
  light-on-primary: "#ffffff"
  light-primary-surface: "#f2e6f3"
  light-surface: "#fafafa"
  light-surface-sidebar: "#e3e4e8"
  light-surface-panel: "#efeff1"
  light-surface-raised: "#ffffff"
  light-surface-selected: "#d5d8df"
  light-line: "#cfd1d8"
  light-border: "#b0b4be"
  light-on-surface: "#343843"
  light-on-surface-secondary: "#464a56"
  light-on-surface-muted: "#5a5e6a"
  light-failed: "#b3261e"
  light-added: "#2f6b2e"
  light-added-surface: "#dcefda"
  light-added-mark: "#50a14f"
  light-removed: "#a83025"
  light-removed-surface: "#fbe0dc"
  light-removed-mark: "#e45649"
  light-unchanged-mark: "#a6a9b1"
  light-code-keyword: "#9a249a"
  light-code-string: "#37702f"
  light-code-number: "#855200"
  light-code-function: "#2c5fcf"
typography:
  body:
    fontFamily: Recursive Sans
    fontSize: 15px
    fontWeight: 400
    lineHeight: 24px
  ui:
    fontFamily: Recursive Sans
    fontSize: 14.5px
    fontWeight: 400
    lineHeight: 20px
  ui-strong:
    fontFamily: Recursive Sans
    fontSize: 14.5px
    fontWeight: 600
    lineHeight: 20px
  label:
    fontFamily: Recursive Sans
    fontSize: 13px
    fontWeight: 400
    lineHeight: 20px
  micro:
    fontFamily: Recursive Sans
    fontSize: 12px
    fontWeight: 400
    lineHeight: 14px
  code:
    fontFamily: Recursive Mono
    fontSize: 13px
    fontWeight: 400
    lineHeight: 21px
rounded:
  sm: 5px
  md: 8px
spacing:
  xs: 4px
  sm: 8px
  md: 16px
  lg: 24px
components:
  button-primary:
    backgroundColor: "{colors.primary}"
    textColor: "{colors.on-primary}"
    typography: "{typography.ui-strong}"
    rounded: "{rounded.sm}"
    height: 30px
  button-secondary:
    backgroundColor: "{colors.surface-raised}"
    textColor: "{colors.on-surface}"
    typography: "{typography.ui}"
    rounded: "{rounded.sm}"
    height: 30px
  status-needs-user:
    backgroundColor: "{colors.primary}"
    textColor: "{colors.on-primary}"
    typography: "{typography.label}"
    rounded: "{rounded.sm}"
    height: 20px
  list-row:
    textColor: "{colors.on-surface-secondary}"
    typography: "{typography.ui}"
    rounded: "{rounded.sm}"
    height: 32px
  list-row-selected:
    backgroundColor: "{colors.surface-selected}"
    textColor: "{colors.on-surface}"
    typography: "{typography.ui-strong}"
  sent-message:
    backgroundColor: "{colors.surface-selected}"
    textColor: "{colors.on-surface}"
    typography: "{typography.body}"
    rounded: "{rounded.md}"
  approval:
    backgroundColor: "{colors.primary-surface}"
    textColor: "{colors.on-surface}"
  message-box:
    backgroundColor: "{colors.surface-raised}"
    rounded: "{rounded.md}"
  menu:
    backgroundColor: "{colors.surface-raised}"
    textColor: "{colors.on-surface}"
    rounded: "{rounded.md}"
  diff-line-added:
    backgroundColor: "{colors.added-surface}"
    typography: "{typography.code}"
  diff-line-removed:
    backgroundColor: "{colors.removed-surface}"
    typography: "{typography.code}"
omitted:
  - section: motion
    reason: Timing and easing are left to implementation.
---

# Marimba design system

This is a temporary guide to how new screens should look, and the few rules they all follow. Once something is built, the code is right and this file isn't updated to match. It leaves interaction details to implementation. For what the app does, see [PRD.md](PRD.md).

The app still has the previous look: near-black, with Special Gothic and cyan. Change `crates/app/src/theme.rs` to these values before building another screen, so the two looks don't mix.

The values above are exact. The [mocks](#mocks) show them in use, but they are examples and not specs to copy pixel for pixel.

![The workspace: sessions, checkpoints, conversation and change map](docs/design/workspace.png)

## Overview

Marimba is for software engineers who run several coding agents at once. It should feel calm, dense and quick, and familiar to someone coming from an editor.

Five rules matter more than anything else here:

1. **Lavender means something needs you.** It's always a solid fill, or the tint behind an approval. Areas are told apart by shades of slate.
2. **The conversation always stays.** Every other column can be hidden, and its title bar button never moves, so it's easy to bring back.
3. **Code changes start closed.** The change map shows what changed at a glance and opens the full diff.
4. **Actions live on the thing they affect.** Right-click a file to open it in an editor, and restore a checkpoint from its own row. Don't collect actions in a global bar.
5. **Use conventions developers already know.** If something needs a legend, redesign it.

## Colors

The app has a dark and a light theme, and follows macOS. The colours are based on Atom One. Names without a prefix are the dark theme, and `light-` holds the light value for the same job.

- **Primary** marks what is waiting on the user: an approval, a session to review, the button that answers a request. Don't use it for decoration, links, menus or ordinary buttons. Keywords in code are a similar purple, so "needs you" is never plain purple text.
- **Surfaces** separate the areas: `surface-sidebar` for the title bar and sessions, `surface-panel` for checkpoints, the change map and file headers, and `surface` for the conversation and code. `surface-raised` is for the message box, comments, buttons and menus, and `surface-selected` for selected and hovered rows, and for messages the user sent.
- **Text** has three levels. Use `on-surface` for titles and selected items, `on-surface-secondary` for reading text, and `on-surface-muted` for supporting details and undone checkpoints. On `surface-selected`, muted text is too faint, so use secondary.
- **Failed** is for the word "failed". Stopped and denied stay muted, because the user chose those.
- **Added and removed** each have three values: text, line background, and a stronger mark for the change map.
- **Code** is `on-surface`, with Atom One's colours for keywords, strings, numbers and functions.

Text needs a contrast of at least 4.5:1 against what it sits on. Titles stay below about 13:1, so they aren't harsh.

## Typography

[Recursive](https://fonts.google.com/specimen/Recursive) is one font family with a sans for the interface and a mono for code. It uses the Open Font License. The mocks set its Casual axis to 0.35, for slightly rounded letters.

Recursive is a variable font, and GPUI can't set its axes. The app needs fixed files for the sans in regular and semibold, and the mono in regular.

- **body:** what the user and the agent said, at the same size and weight.
- **ui** and **ui-strong:** rows, buttons, menus, column titles.
- **label:** status, times, group names, usage.
- **micro:** file names in the change map only.
- **code:** diffs, line counts, commands.

Code inside a sentence is about 0.9 times the size of the text around it. Use the code font only for code, paths, commands, branches, worktrees and line counts.

## Layout

A title bar runs across the top, with columns below it. From left to right:

| Column | Shows | At first | Width in the mocks |
|---|---|---|---|
| Sessions | Every session, grouped by repo, and usage left per provider | Open | 280px |
| Checkpoints | One row per turn, numbered to match the conversation | Open | 278px |
| Conversation | Requests, replies, approvals and the message box | Always open | The rest, up to 800px wide |
| Changes | Diffs for the selected checkpoint or the whole session | Closed | 520px |
| Change map | A tiny outline of each changed file | Open | 104px |

Selecting a checkpoint updates the conversation, the changes and the map together.

The title bar names the session, its project, its branch and its worktree, in that order. The branch and worktree each have an icon, and a tooltip that says which is which. Show the worktree's folder name, with the full path in the tooltip. When space is short, shorten the worktree first, then the branch.

Keep rows on one line and 32px high. Separate areas with surfaces and a 1px `line`, not with cards.

## Elevation & Depth

The app is flat. Depth comes from surface lightness and 1px lines. Only things that float above the page, such as menus and tooltips, have a shadow: `0 10px 28px rgba(0, 0, 0, .28)`.

## Shapes

Use `sm` for buttons, rows and statuses, and `md` for sent messages, the message box, comments and menus. Columns and diffs have square corners.

## Voice & Content Strategy

- Use sentence case everywhere.
- Name buttons with the action: "Restore", "Undo restore", "Show changes".
- Say what happened in plain words, and what happens next: "Restored to checkpoint 5. Your next message removes checkpoints 6 to 9."
- Use one name for each thing: session, checkpoint, changes, change map, branch, worktree.

## Components

- **Buttons:** one primary button at most in each request. Secondary buttons have a 1px `border` outline, and the quietest option is plain text.
- **Lists:** the title is on the left and one short status is on the right. The status is `on-surface-muted`, a solid `primary` label when it needs the user, or `failed`.
- **Checkpoints:** "Restore" replaces the line count when a row is hovered or focused. After a restore, the later checkpoints sit under "Undone" without their colours.
- **Sent messages:** a filled bubble on the right, as wide as its text and at most 80% of the conversation. The agent's reply has no bubble and starts on the left, with the turn's number beside it. The side and the fill show who is speaking, so don't make sent messages bold or full width, or they read as headings.
- **Approvals:** these sit on top of the message box, so the answer is where the user is already typing.
- **Agent activity:** each step is one line with a verb, a target and a result. A running step shows how long it has taken. Files are links that show their changes.
- **Changes:** a switch chooses between the checkpoint and the whole session. Each file can be reverted from its header. A comment says when the agent will get it.
- **Change map:** one short bar per line of the diff, indented like the code, using the three `mark` colours.

## Do's and Don'ts

- Do show when a hidden column needs the user, such as a dot on its title bar button.
- Do make destructive steps reversible, and say so on screen.
- Do support the keyboard, visible focus and reduced motion.
- Do check every screen in both themes.
- Do keep the app still when nothing is happening. The PRD asks for almost no resource use when idle.
- Don't use a one-off colour, font or radius. Put shared values in the app's theme.
- Don't use colour alone to carry meaning. Diffs also have + and −, and statuses have words.
- Don't use gradients, glows or decorative icons.
- Don't add a Commit button to the title bar or the checkpoints.

## Mocks

The sessions, code and numbers in these are made up.

| Mock | Shows |
|---|---|
| Workspace, [dark](docs/design/workspace.png) and [light](docs/design/workspace-light.png) | The default view, with an approval waiting |
| Changes open, [dark](docs/design/changes-open.png) and [light](docs/design/changes-open-light.png) | Reviewing the diff for a checkpoint |
| [Checkpoint restored](docs/design/checkpoint-restored.png) | After going back to an earlier turn |
| [File menu](docs/design/file-menu.png) | Right-clicking a file in the conversation |
| [Conversation only](docs/design/conversation-only.png) | Every other column hidden |

## Left to implementation

Decide these while building:

- Animation, keyboard shortcuts and exact menu items
- Loading, empty and error states
- Which columns give way when the window is narrow
- How to fold a very long sent message, such as a pasted log
- How to revert part of a file. The PRD requires it, but the mocks only revert whole files.
- Where commit, push, pull request and CI status go. The PRD requires them, but no mock shows them yet.

# Instructions for coding agents

- [PRD.md](PRD.md) says what the app does.
- [DESIGN.md](DESIGN.md) is a temporary guide to screens that aren't built yet, with mocks in [docs/design](docs/design).
- This file says how the code is built.

## Stack

A native macOS app. It runs each provider's official CLI as a child process and has no agent loop of its own.

| Area | Choice |
|---|---|
| Language | Rust |
| Interface | [GPUI](https://github.com/zed-industries/gpui), through [GPUI Kit](https://github.com/longbridge/gpui-kit) |
| Async work | `tokio` |
| Claude | `claude`, with `stream-json` input and output |
| ChatGPT | `codex app-server` |
| Gemini | `agy acp` |
| Storage | SQLite, through `rusqlite` |
| Git, pull requests and CI status | The user's own `git` and `gh` |

## Crates

| Crate | Holds | Can depend on |
|---|---|---|
| `app` | The interface, and startup | All the others |
| `agent-core` | Sessions, storage, Git, rules and skills | `session-model`, `platform` |
| `providers` | One adapter per CLI | `session-model`, `platform` |
| `session-model` | Session states, commands and events, with no file, network or process code | None |
| `platform` | Code for one operating system | None |

`xtask` holds the checks, and the commands that drive the app, record Claude Code and look for untested code. It isn't part of the app, so no crate depends on it.

## Rules checked by tools

`cargo xtask check` runs every check. To run one, add its name, such as `cargo xtask check lints`. CI runs the same checks, each in its own step, and also checks the pull request title and description.

| Rule | Check |
|---|---|
| No comments in code or config files, except a link to an external source | Custom check |
| Illegal states don't compile. Each state is an enum variant holding only its own data, and fields that depend on each other are private. | The compiler, plus lints against catch-all matches on enums and structs with several bools |
| Crates only depend on what the table above allows, and only `app` uses GPUI | Dependency check |
| `session-model` can't use files, the network or processes | The compiler, through `#![no_std]`, and a custom check that it stays |
| No calls that start an unnamed thread or make a channel without a size limit | Lints, listed in `clippy.toml` |
| Only `providers` checks which provider it's dealing with. Other code asks what the adapter supports. | Custom check |
| No file, folder or module called `util`, `utils`, `helper`, `helpers`, `common` or `misc`, or ending in one of those words, such as `string_utils`. No source file over 400 lines. | Custom check |
| Every direct dependency is on the allowlist in `xtask/src/dependencies.rs`. Ask the user before adding one. | Dependency check |
| Every check in `cargo xtask check` has its own step in `.github/workflows/ci.yml` | Custom check |
| Pull request titles are [conventional commits](https://www.conventionalcommits.org/en/v1.0.0/), such as `feat(app): open an empty window`. The title becomes the commit on `main`. | `.github/workflows/pr-title.yml` |
| Pull request descriptions are 200 words at most, and use the sections in [Pull requests](#pull-requests) | `.github/workflows/pr-description.yml` |

- Set shared lints to `forbid`. `deny` can be bypassed with `#[expect]`.
- Every crate uses the shared lints. If it has its own `clippy.toml`, repeat the root one in it, since it replaces that file instead of adding to it.
- When you add a rule, add its check in the same pull request. If no tool can check it, put it in the next section.

## Rules that need judgement

- The file tree and names explain the code. Someone should be able to find a feature without searching.
- If code needs explaining, rename it or restructure it.
- Code, tests and checks don't read this repo's docs or depend on them.
- Turn outside data, such as CLI output, into our own types where it enters the app. Don't pass raw data further in.
- Delete unused code, and don't build for needs we don't have yet.

## Pull requests

Start the description with one or two sentences on what the pull request does. Then use these sections, in this order:

- `## What changed`: what's different for the user or the codebase.
- `## Screenshots`: every visible change, with before and after for an existing screen, or "Nothing visible changed". This repo is public, so keep private projects and conversations out.
- `## Limits`: what doesn't work yet, risks, and any steps needed to merge. Leave it out if there are none.
- `## Testing`: what you checked, and what you didn't.

Describe the result, not how you got there.

Take screenshots with `cargo xtask drive`. It runs the real app without showing its window, with a made-up project and the fake CLI, and follows one command per line:

```bash
cargo xtask drive <<'END'
click label:"Message Claude"
type "Use tools"
key enter
touch finish-tools
until label:Send
screenshot ./target/after.png
END
```

- `until` waits for a button or field to appear. Use it instead of `wait`, which can take the picture too early.
- `touch` creates a file in the project. The fake CLI holds some turns open until one exists.
- `find role:button` lists the buttons on screen. The other commands are in `src/driver/command.rs` in the `gpui-kit` crate.
- The messages the fake CLI understands are in `crates/app/tests/end_to_end/fake_claude/main.rs`.

To attach a screenshot, put `![What it shows](./target/after.png)` in its section and pass `--attach ./target/after.png` to `gh`.

## Threads and memory

- Nothing blocks the main thread. It only handles input, interface state and drawing.
- Every thread we create has one job. Name it when you use a `Builder`, since no check notices a missing name there.
- Every queue has a size limit. No check covers one that isn't a channel, such as a `Vec`. When a queue is full, merge text updates, but never drop an approval or the end of a turn.
- Load older messages from SQLite when they're needed. Don't keep whole conversations in memory.
- Nothing polls or repeats when the app is idle. The one exception is CI status, while a pull request is on screen and its checks are running.
- Stop an agent's process when its session is idle, but never during a turn, a background task or an unanswered approval.

## Tests

End-to-end tests drive the real app with real Git and SQLite, and fake CLIs. They use simulated time, so they give the same result on every run. Name each test file after what it protects, such as `idle_app_draws_no_frames.rs`.

Recordings of the real Claude Code check that the adapter still understands it. After a Claude Code update, run `cargo xtask claude`. It needs `claude`, but no account or tokens, because a scripted API stands in for the model. It prints fields that are new or gone, replaces the recordings if every session finishes, and fails if the app would show something else. Commit the new recordings. Don't edit them by hand.

Before you open a pull request that changes Rust code, run `cargo xtask mutants` once, in the background. It breaks the code you changed since `origin/main` in small ways, and lists as `MISSED` the breaks that no test notices. A `TIMEOUT` made the tests hang, so it counts as noticed. For each `MISSED` break:

- Add a test if a user could notice the break.
- Simplify the code if the broken part isn't needed.
- Otherwise, say why it's fine under `## Testing`. Skip breaks that only change colour or spacing.

It can't make breaks that need knowledge of the app, such as hiding a warning, so still try those by hand on risky code like approvals.

These limits fail the pull request:

- An idle app draws no frames.
- The interface updates at most once per screen refresh, however fast text arrives.
- A session with 10,000 messages builds as many rows as one with 100.
- No agent processes are left once every session is idle.

## UI work

The code is the source of truth for anything already built. `DESIGN.md` and its mocks will be deleted once the interface is established.

- Shared colours, type, spacing and radii live in `crates/app/src/theme.rs`. A size that only one component uses lives with that component.
- Before you build a new screen, read `DESIGN.md` and look at the mocks it lists. Treat the mocks as examples of the rules. Where `DESIGN.md` leaves something open, decide it in the implementation.
- Add each value to the code with the first screen that uses it. Don't add new ones to `DESIGN.md`.

## Keep the docs accurate

If a change makes anything in `PRD.md` or this file untrue, update that doc in the same pull request.

If the code and a doc already disagree, point it out. Don't quietly follow either.

- **`PRD.md` and the rules in this file:** fix the code. Ask the user before changing a requirement or a rule.
- **The stack and crates in this file:** fix whichever is wrong, and say which one you changed and why.
- **`DESIGN.md`:** follow the code for anything already built, and leave the doc as it is.

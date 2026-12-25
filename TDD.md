# Agent Workspace technical design

Status: draft. This covers the main decisions only. [PRD.md](PRD.md) says what the app does, and [DESIGN.md](DESIGN.md) says how it looks. Nothing here has been built yet.

## Summary

A native macOS app written in Rust, with its interface built on GPUI. It doesn't run an agent loop of its own. It starts each provider's official CLI as a child process, turns their output into one common stream of events, and shows it.

```mermaid
flowchart TD
    app["app<br/>GPUI interface"] -->|commands| core["agent-core<br/>sessions, storage, Git, rules and skills"]
    core -->|events| app
    core --> providers["providers<br/>one adapter per CLI"]
    providers --> claude["claude"]
    providers --> codex["codex app-server"]
    providers --> agy["agy acp"]
    core --> data[("SQLite and snapshots")]
    core --> git["git and gh"]
```

Arrows show messages at runtime. [Crate dependencies](#crates) are listed below.

## Main decisions

1. **Run the official CLIs.** It's the one route that works for all three subscriptions. The user signs in through each CLI, and the app never reads or stores those credentials.
2. **Keep the interface out of the core.** `agent-core` takes commands and sends events, and knows nothing about GPUI. Both are plain data that can be saved or sent between processes. The core can be tested without a window, and the interface can be replaced.
3. **Hide provider differences behind one interface.** Each adapter says what its CLI supports. The rest of the app checks those capabilities and never the provider's name.
4. **Take our own file snapshots.** Claude's file rewind misses most shell command and subagent changes, and Codex's revert leaves files alone. Checkpoints can't rely on either.

## Tech stack

| Area | Choice | Why |
|---|---|---|
| Language | Rust, 1.100 or later | One language for the interface and the core, with tight control of memory and threads |
| Interface | [GPUI](https://github.com/zed-industries/gpui) through [GPUI Kit](https://github.com/longbridge/gpui-kit) 1.1 | Draws on the GPU without a browser engine. The kit has the Markdown, diff, code editor and long-list components we need. |
| Async work | `tokio` | Handles many child processes on a few threads |
| Claude | `claude` with `stream-json` input and output | The documented way to run Claude Code from languages other than TypeScript and Python |
| ChatGPT | `codex app-server` | The interface OpenAI provides for apps like this one |
| Gemini | `agy acp`, using the `agent-client-protocol` crate | Antigravity's documented interface for other apps |
| MCP | `rmcp`, the official Rust SDK | Hosts the small local tool that Claude Code calls to ask for approval |
| Storage | SQLite through `rusqlite` | Fast, local, and a single file |
| Git | The user's `git` | Keeps their settings, hooks and credentials working |
| Pull requests and CI | GitHub's `gh` | Uses the sign-in the user already has |
| File watching | `notify` | Notices changes to rules and skills without polling |

GPUI hasn't reached 1.0, so its updates can break our code. GPUI Kit requires one exact GPUI version, so the two are upgraded together, on purpose.

## File structure

This is the planned layout. Only the documents and mocks exist today.

```text
agent-workspace/
├── AGENTS.md, CLAUDE.md         Instructions for coding agents
├── PRD.md, TDD.md, DESIGN.md
├── Cargo.toml, Cargo.lock       Workspace and dependency versions
├── rust-toolchain.toml          Pinned Rust version
├── .github/workflows/           Checks on macOS and Windows
├── assets/                      Fonts and app icon
├── docs/design/                 Mocks
├── specs/                       TLA+ model of sessions and checkpoints
├── xtask/                       One command for all checks
└── crates/
    ├── app/
    │   ├── clippy.toml          Bans blocking calls in this crate only
    │   └── src/
    │       ├── main.rs          Starts the app, or the approval helper
    │       ├── theme.rs         Generated from DESIGN.md
    │       └── views/           Sessions, checkpoints, conversation, changes, change map, settings
    ├── session-model/
    │   └── src/                 Session states, commands, events and the adapter interface
    ├── agent-core/
    │   └── src/
    │       ├── session/         Runs sessions using the model
    │       ├── store/           SQLite
    │       ├── checkpoints/     Snapshots and restores
    │       ├── git/             Worktrees, diffs and pull requests
    │       └── library/         Rules, skills and MCP servers: sync and import
    ├── providers/
    │   ├── src/
    │   │   ├── claude/
    │   │   ├── codex/
    │   │   └── antigravity/
    │   └── tests/fixtures/      Recorded CLI sessions
    ├── platform/
    │   └── src/
    │       └── macos/           Finding CLIs, stopping processes, opening editors, app folders
    ├── e2e/                     Fake CLIs and end-to-end tests
    └── benchmarks/              Performance checks
```

### Crates

| Crate | Depends on | PRD requirements |
|---|---|---|
| `app` | `session-model`, `agent-core`, `providers`, `platform` | 1, 2, and the interface for all the others |
| `session-model` | None of the others | The session rules behind 8, 10 and 12 |
| `agent-core` | `session-model`, `platform` | 4 to 14 |
| `providers` | `session-model`, `platform` | 3, 4, 7, 8, 10, 14 |
| `platform` | None of the others | 2, and support for later operating systems |

`app` passes the adapters to `agent-core` at startup, so `agent-core` and `providers` never depend on each other. `session-model` has no file, network or process code, so its rules can be tested on their own. `e2e` and `benchmarks` are only used for testing. Benchmarks run on their own, because building them with the other crates turns on GPUI's test features, which GPUI says benchmarks must avoid.

## How it works

### Providers and processes

This comes from each provider's documentation in December 2026. We haven't tested it against the CLIs yet.

| | Claude | Codex | Antigravity |
|---|---|---|---|
| **Processes** | One per session | One shared by all sessions | One per session, with `--process-per-session` |
| **Approvals** | Calls our [approval helper](#claude-approvals) | Asks over the connection | Asks over the connection |
| **Resume** | By session ID | By thread ID | By session ID |
| **Branch from an earlier turn** | No documented CLI option | Yes | Yes, but that part of the protocol is a draft |
| **Subagent progress** | Messages carry the ID of the call that started them | Each subagent has its own thread | Not covered in its docs, to test |
| **Usage left** | `/usage`, plus events near a limit | Can be read at any time | `/usage` |

An agent's process stops after its session has been idle for a while, and resumes when the user returns. It never stops during a turn, a background task or an unanswered approval. If the user sends a message while a process is stopping, the app keeps it and delivers it after the restart.

This matters most for Claude and Antigravity, where every open session has its own process. Ten Claude processes averaged about 74 MB each on the development Mac, using the memory figure from `top`. `ps` measures memory differently and shows about three times more. Antigravity hasn't been measured.

Each adapter sets a minimum CLI version, because CLIs can update themselves. The app checks it at startup and asks the user to update if theirs is too old.

### Claude approvals

- Claude Code asks for approval by calling an MCP tool. It starts the app's own binary in a helper mode, and the helper passes the request to the running app over a private local socket.
- By default, Claude Code gives up on an unanswered request after 30 minutes. The app turns that limit off and raises the overall limit of about 28 hours. If a request still expires, the app says so.
- Claude's multiple-choice questions work differently. A hook pauses the turn, the app shows the question, and the session resumes with the answer.
- Some MCP servers mark tools as needing the user directly. Claude Code always denies those here, even if the user approves, so the app has to explain why.

### Sessions and checkpoints

- Each session gets its own Git worktree and branch.
- Snapshots go in a separate Git repository that the app owns, one per project, in its own data folder. Nothing appears in the project's history or gets pushed.
- The snapshot repository starts as a local clone of the project, with a copy of the worktree's index, so Git only reads files that changed. Before a new session's first snapshot, the app fetches any new commits from the project.
- Some files are stored differently from how they look on disk, such as Git LFS files and converted line endings. The app reads those again, which takes longer, so a snapshot always holds the exact contents.
- The app takes a snapshot when a session starts, when each turn ends, and when the user sends the next message. The last one catches changes from background tasks and the user's own edits.
- Each snapshot also records the current commit, the branch and what was staged. Staged changes can't be recorded during a merge conflict, so the app only restores the files in that case.
- Deleting a session deletes its snapshots.

**Restoring**

1. The agent and its background tasks must be stopped first. The app offers a button for this, because a dev server may never stop by itself.
2. The app takes another snapshot, so the restore can be undone until the next message.
3. It puts back every file from the checkpoint and removes files created since. Files ignored by Git aren't touched.
4. It moves the branch back only if the agent's newer commits haven't been pushed. Otherwise the commits stay, and the restored files show up as uncommitted changes.
5. It compares the files with the checkpoint again, and tells the user if something is still changing them.

The agent's conversation only changes when the user sends the next message. Codex and Antigravity can branch from the restored turn. For Claude, the app starts a new session and gives it the conversation up to that point.

**Repositories inside the project,** including submodules, get their own snapshots, because Git skips their contents. The app restores their files but not their Git history. It never deletes one that was created after the checkpoint, and tells the user it's still there.

We tested snapshots and file restores in throwaway folders, including submodules and a folder without Git. Empty folders don't come back. With 20,000 files, each snapshot took about 0.1 seconds, including the first. A folder without Git has nothing to start from, so its first snapshot takes about 10 seconds. The first message waits for the first snapshot.

### Rules, skills and MCP servers

One set of files is the source, and the app links or copies it to where each CLI looks:

| | Source | Claude | Codex | Antigravity |
|---|---|---|---|---|
| **Rules** | `~/.agents/AGENTS.md` | `~/.claude/CLAUDE.md` | `~/.codex/AGENTS.md` | `~/.gemini/AGENTS.md` |
| **Skills** | `~/.agents/skills/` | `~/.claude/skills/` | Reads the source | Reads the source |

The app never overwrites a file it didn't create. It shows the difference and offers to import it.

MCP servers are kept in one list. Claude and Antigravity can receive it for each session, without changes to the user's own settings. Codex reads its servers from its config file.

### Storage

SQLite holds projects, sessions, conversation events, checkpoint details and settings, in `~/Library/Application Support`. Snapshot repositories sit next to it. On the same disk, they share the project's Git data at first and grow as files change. For a folder without Git, they hold a full copy of its files. Code stays in Git, and each CLI keeps its own history and credentials.

## Performance

The PRD asks for an app that stays responsive with several agents running and uses almost nothing when idle. The design supports that this way:

- **Streaming:** text from agents is grouped, so the screen updates at most once per frame. Queues have a size limit, so a fast agent can't fill memory. When one is full, text updates are merged, but approvals and turn endings are never dropped. A slow session can't hold up others on the same connection.
- **Long sessions:** only visible rows are drawn, and older messages load from SQLite when needed.
- **Idle:** the app redraws only when something changes. It has no repeating timers, except to check CI status while a pull request is visible and its checks are still running. GPUI Kit's text cursor blinks forever by default, so the app sets it to stop after a short delay.

### Threads

| Thread | What it runs |
|---|---|
| Main | Input, interface state, layout and drawing |
| macOS shared pool | GPUI's own background work. macOS decides its size. |
| `tokio` workers, 2 | CLI input and output, and one task per session |
| `tokio` blocking pool, up to 4 | Reading and hashing files |
| SQLite, 1 for writing and 1 for reading | All database work |
| File watcher, 1 | Receiving file changes |

These sizes are starting points we haven't tested. Git runs as separate processes, with a limit on how many run at once. Every thread we create has a name, and a lint rule bans direct blocking calls in `app`.

## Testing

- **Adapters** replay recorded CLI sessions, so tests don't need a subscription or a network.
- **The core** is tested without a window, using real temporary Git repositories.
- **The interface** uses GPUI Kit's windowless tests.
- **End-to-end** tests run on every pull request. They drive the real app through GPUI Kit's `driver`, with real Git and SQLite, and fake CLIs that also check what the app sends. The `driver` stays out of public builds.
- **Real CLIs** are tested on a schedule, on a Mac that's signed in, to catch format changes. This uses a subscription, so the tests stay small.
- **Crashes** are tested by killing the app or a CLI during a turn, a snapshot and a restore.
- **Performance** checks replay a long session with several agents streaming, and compare the results with a baseline saved from the prototype. Comparing only with the last build would let small slowdowns add up.

### Counted limits

These give the same result on every run, so breaking one fails the pull request. There are no time or memory targets yet.

- **Idle:** no frames are drawn.
- **Streaming:** the interface updates at most once per screen refresh, however many events arrive.
- **Long sessions:** a session with 10,000 messages builds as many rows as one with 100.
- **Queues:** none goes over its size limit, and approvals and turn endings all arrive, in order.
- **Database:** the main queries use an index, with no full scans or extra sorting.
- **Snapshots:** the number of Git commands doesn't grow with the number of files. Each repository inside the project adds a fixed number.
- **Processes:** none are left once every session has been idle for long enough. A session with a running turn, a background task or an unanswered approval isn't idle.

Tests use simulated time. Text is grouped on GPUI's clock and idle agents are timed on `tokio`'s, because tests can control both.

### One command

`cargo xtask check` runs the formatting, lint, dependency and test checks, both locally and in CI.

## Verification

Sessions and checkpoints run at the same time, so their rules are easy to get wrong. One TLA+ model covers both, and is written before the code in `session-model`. It checks three rules:

1. Restored files stay restored until the next message.
2. The latest checkpoint matches the files at the moment the next message is sent.
3. No message is lost while an idle process is stopping.

The Rust code is then tested against the same rules with random sequences of events, using `proptest-state-machine`. A quick script found that an earlier version of this design broke all three rules, and that this version breaks none. That checks the design, not the code.

## Other operating systems

GPUI also runs on Windows and Linux, so the interface can move with the core. Code for one operating system goes in `platform` only. Checks build `session-model`, `agent-core` and `providers` on Windows from the start to catch mistakes early, although Windows isn't supported in v1. `platform` needs a small Windows stub for this.

## First step

Build a small prototype before anything else: one window that replays a long session with several agents streaming. We haven't run GPUI yet, and this shows whether it stays smooth while streaming and quiet when idle. If it doesn't, keep `agent-core` and `providers`, and build the interface with Swift and AppKit.

## Open questions

1. **Claude restore:** branching from an earlier message is documented only in the TypeScript and Python SDKs. Is a new session with the earlier conversation good enough, or is a small helper process worth it?
2. **Pull requests:** is GitHub enough for v1? This design assumes so.
3. **Folders without Git:** checkpoints work, but worktrees and pull requests need a Git repository. Do we ask the user to create one, or turn those features off?
4. **ChatGPT sign-in:** do we start with Codex sign-in, or go straight to Sign in with ChatGPT, which OpenAI recommends?
5. **Idle time:** how long should a session be idle before its process stops?
6. **Release:** a signed and notarized download needs a paid Apple Developer account. Who holds it?

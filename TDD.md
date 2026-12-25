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
    core --> data[("SQLite")]
    core --> git["git and gh"]
```

Arrows show messages at runtime. [Crate dependencies](#crates) are listed below.

## Main decisions

1. **Run the official CLIs.** It's the one route that works for all three subscriptions. The user signs in through each CLI, and the app never reads or stores those credentials.
2. **Keep the interface out of the core.** `agent-core` takes commands and sends events, and knows nothing about GPUI. It can be tested without a window, and the interface can be replaced.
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

GPUI hasn't reached 1.0, so its updates can break our code. Pin exact versions and upgrade on purpose.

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
└── crates/
    ├── app/
    │   ├── src/
    │   │   ├── main.rs          Starts the app and connects the crates
    │   │   ├── theme.rs         Generated from DESIGN.md
    │   │   └── views/           Sessions, checkpoints, conversation, changes, change map, settings
    │   └── benches/             Performance checks
    ├── agent-core/
    │   └── src/
    │       ├── session/         Session state, commands and events
    │       ├── provider.rs      The interface every adapter implements
    │       ├── store/           SQLite
    │       ├── git/             Worktrees, checkpoints, diffs and pull requests
    │       └── library/         Rules, skills and MCP servers: sync and import
    ├── providers/
    │   ├── src/
    │   │   ├── claude/
    │   │   ├── codex/
    │   │   └── antigravity/
    │   └── tests/fixtures/      Recorded CLI sessions
    └── platform/
        └── src/
            └── macos/           Finding CLIs, stopping processes, opening editors, app folders
```

### Crates

| Crate | Depends on | PRD requirements |
|---|---|---|
| `app` | `agent-core`, `providers`, `platform` | 1, 2, and the interface for all the others |
| `agent-core` | `platform` | 4 to 14 |
| `providers` | `agent-core`, `platform` | 3, 4, 7, 8, 10, 14 |
| `platform` | None of the others | 2, and support for later operating systems |

`app` passes the adapters to `agent-core` at startup, so `agent-core` never depends on `providers`.

## How it works

### Providers and processes

This comes from each provider's documentation in December 2026. We haven't tested it against the CLIs yet.

| | Claude | Codex | Antigravity |
|---|---|---|---|
| **Processes** | One per session | One shared by all sessions | One shared by all sessions |
| **Approvals** | Calls our local MCP tool | Asks over the connection | Asks over the connection |
| **Resume** | By session ID | By thread ID | By session ID |
| **Subagent progress** | Messages carry the ID of the call that started them | Each subagent has its own thread | Not covered in its docs, to test |
| **Usage left** | `/usage`, plus events near a limit | Can be read at any time | `/usage` |

An agent's process stops after its session has been idle for a while, and resumes when the user returns. It never stops during a turn, a background task or an unanswered approval. This matters most for Claude, where every open session is a separate process. Ten of them averaged about 74 MB each on the development Mac.

### Sessions and checkpoints

- Each session gets its own Git worktree and branch.
- When a session starts and after each turn, the app saves a snapshot of the worktree as a hidden Git ref, `refs/agent-workspace/checkpoints/<session>/<turn>`. A temporary index is used, so the user's staged files, branch and history don't change. A quick test confirmed this, and that restoring brings back staged, unstaged and new files exactly.
- Before a restore, the app takes another snapshot, so the restore can be undone.
- The agent's conversation only changes when the user sends the next message. Codex can branch from an earlier turn. For the others, the app starts a new session and gives it the conversation up to that point.

### Rules, skills and MCP servers

One set of files is the source, and the app links or copies it to where each CLI looks:

| | Source | Claude | Codex | Antigravity |
|---|---|---|---|---|
| **Rules** | `~/.agents/AGENTS.md` | `~/.claude/CLAUDE.md` | `~/.codex/AGENTS.md` | `~/.gemini/AGENTS.md` |
| **Skills** | `~/.agents/skills/` | `~/.claude/skills/` | Reads the source | Reads the source |

The app never overwrites a file it didn't create. It shows the difference and offers to import it.

MCP servers are kept in one list. Claude and Antigravity can receive it for each session, without changes to the user's own settings. Codex reads its servers from its config file.

### Storage

SQLite holds projects, sessions, conversation events, checkpoints and settings, in `~/Library/Application Support`. Code stays in Git, and each CLI keeps its own history and credentials.

## Performance

The PRD asks for an app that stays responsive with several agents running and uses almost nothing when idle. The design supports that this way:

- **Main thread:** draws the interface and nothing else. Reading files, Git, parsing and storage all run elsewhere.
- **Few threads:** a small fixed `tokio` pool for CLI output, one thread for SQLite writes, and a limit on Git commands running at once.
- **Streaming:** text from agents is grouped, so the screen updates at most once per frame. Queues have a size limit, so a fast agent can't fill memory.
- **Long sessions:** only visible rows are drawn, and older messages load from SQLite when needed.
- **Idle:** no repeating timers or polling. The app redraws only when something changes.

## Testing

- **Adapters** replay recorded CLI sessions, so tests don't need a subscription or a network.
- **The core** is tested without a window, using real temporary Git repositories.
- **The interface** uses GPUI Kit's windowless tests.
- **Performance** checks replay a long session with several agents streaming, and compare CPU, memory and frame times with earlier builds.

## Other operating systems

GPUI also runs on Windows and Linux, so the interface can move with the core. Code for one operating system goes in `platform` only. Checks build on Windows from the start to catch mistakes early, although Windows isn't supported in v1.

## First step

Build a small prototype before anything else: one window that replays a long session with several agents streaming. We haven't run GPUI yet, and this shows whether it stays smooth while streaming and quiet when idle. If it doesn't, keep `agent-core` and `providers`, and build the interface with Swift and AppKit.

## Open questions

1. **Claude restore:** branching from an earlier message is documented only in the TypeScript and Python SDKs. Is a new session with the earlier conversation good enough, or is a small helper process worth it?
2. **Pull requests:** is GitHub enough for v1? This design assumes so.
3. **Folders without Git:** worktrees and checkpoints need a Git repository. Do we ask the user to create one, or turn those features off?
4. **ChatGPT sign-in:** do we start with Codex sign-in, or go straight to Sign in with ChatGPT, which OpenAI recommends?
5. **Idle time:** how long should a session be idle before its process stops?
6. **Release:** a signed and notarized download needs a paid Apple Developer account. Who holds it?

# Agent Workspace PRD

Tentative product name: Marimba (marimba.dev)

## Overview

A fast, open-source macOS workspace for coding with AI agents. It brings Claude, Gemini, and ChatGPT into one interface, using the subscriptions you already pay for and one shared set of rules and skills.

## Problem

- Each provider has its own app, so work is scattered.
- Rules and skills are set up separately for each provider and drift apart.
- Reviewing agent work means switching between a chat window and an editor.

## Target user

Developers on macOS who code with AI agents daily and use one or more of these subscriptions.

## Requirements

1. **GUI:** A desktop interface for agent coding sessions, similar to Claude Code or T3 Code.
2. **Files:** Open files in the app, or right-click to open them in VS Code or another editor.
3. **Subscriptions:** Use Claude, Gemini, and ChatGPT subscriptions by running each provider's official, unmodified CLI (Claude Code, Antigravity, Codex), signed in by the user.
4. **Model picker:** Choose the provider and model for each session.
5. **Unified rules and skills:** Keep one source and sync it automatically to Claude, Gemini, and ChatGPT.
6. **Import:** Bring in existing rules and skills from any supported provider.
7. **MCP:** Connect MCP servers and use them in sessions.
8. **Subagents:** Let agents delegate work to subagents, and show their progress.
9. **Diff review:** Show changes per turn and per session, with inline comments to the agent and partial reverts.
10. **Approvals:** Approve or deny agent actions in one interface, mapped to each provider's permission modes.
11. **Isolated sessions:** Give each session its own git worktree, so parallel agents don't overwrite each other.
12. **Checkpoints:** Undo an agent's turn, including its file changes.
13. **Git flow:** Commit, push, open pull requests, and see CI status.
14. **Usage display:** Show remaining limits per subscription and context used per session.

## Performance

Speed and low resource use are core features. Design and implementation must account for CPU, threads, and memory from the start. The app should stay responsive while several agents run, and use almost no resources when idle.

## Platform

macOS first. Keep the core portable so other operating systems can be added later.

## License

[Apache-2.0](LICENSE).

## Out of scope for v1

- Windows and Linux
- Replacing a full IDE

## Key risk

Providers restrict how third-party apps can use consumer subscriptions. Confirm that each integration is allowed before a public release.

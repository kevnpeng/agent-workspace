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
8. **Subagents:** Let agents delegate work to subagents from the same provider, and show their progress.
9. **Diff review:** Show changes per turn and per session, with inline comments to the agent and partial reverts.
10. **Approvals:** Approve or deny agent actions in one interface, mapped to each provider's permission modes.
11. **Isolated sessions:** Give each session its own git worktree, so parallel agents don't overwrite each other.
12. **Checkpoints:** Go back to an earlier turn, including files changed by shell commands and subagents. The app takes its own snapshots, so this works the same for every provider. The conversation continues from the restored turn, and a restore can be undone until the next message. Files ignored by Git aren't restored.
13. **Git flow:** Commit, push, open pull requests, and see CI status.
14. **Usage display:** Show remaining limits per subscription and context used per session.

## Performance

Speed and low resource use are core features. Design and implementation must account for CPU, threads, and memory from the start. The app should stay responsive while several agents run, and use almost no resources when idle.

Starting targets, to revisit after the first prototype:

- **Idle CPU:** under 1% of one core.
- **Memory:** under 150 MB for the app itself, not counting the provider CLIs.
- **Smoothness:** no frame over 16 ms while five agents stream and a 10,000-message session is open.
- **Idle agents:** stop their processes, and resume them when the user comes back.

## Platform

macOS 15 or later first. Keep the core portable so other operating systems can be added later.

## Out of scope for v1

- Windows and Linux
- Replacing a full IDE
- Subagents across providers, such as Claude delegating to Codex

## License

Apache-2.0. Add the license file before the repository goes public.

## Key risk

Providers restrict how third-party apps can use consumer subscriptions, and they can change the rules at any time. As of December 2026:

- **Claude:** Users can sign in to the unmodified Claude Code with their own subscription. The app can't offer Claude login, handle Claude credentials, or send requests through a user's plan itself. Running Claude Code inside a product also means agreeing to Anthropic's Commercial Terms. ([Claude Code legal page](https://code.claude.com/docs/en/legal-and-compliance))
- **ChatGPT:** Local and open-source apps can keep using Codex sign-in, though OpenAI recommends moving to Sign in with ChatGPT. Commercial and hosted services can't use Codex sign-in. ([Codex app-server docs](https://developers.openai.com/codex/app-server))
- **Gemini:** Third-party interfaces can run the unmodified Antigravity CLI. ([Antigravity FAQ](https://antigravity.google/docs/faq)) Gemini CLI no longer works with Google AI Pro and Ultra plans. ([Google announcement](https://developers.googleblog.com/an-important-update-transitioning-gemini-cli-to-antigravity-cli/))

What could still go wrong:

- Anthropic paused a plan to bill third-party use separately from subscription limits, and could bring it back. ([Zed's summary](https://zed.dev/blog/anthropic-subscription-changes))
- A paid or hosted version would need OpenAI's approval.

Check these rules again before a public release.

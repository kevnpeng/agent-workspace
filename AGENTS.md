# Instructions for coding agents

- [PRD.md](PRD.md) says what the app does.
- [DESIGN.md](DESIGN.md) says how it looks, with mocks in [docs/design](docs/design).
- [TDD.md](TDD.md) says how it's built: the tech stack, file structure and main technical decisions.

## UI work

Before you design or build a screen:

1. Read `DESIGN.md` and look at the mocks it lists.
2. Use its colours, type, spacing and radii. If you need a new one, add it to `DESIGN.md` in the same change.
3. Treat the mocks as examples of the rules. Where `DESIGN.md` leaves something open, decide it in the implementation.

## Keep the docs accurate

If a change makes anything in `PRD.md`, `TDD.md` or `DESIGN.md` untrue, update that doc in the same pull request.

If the code and a doc already disagree, point it out. Don't quietly follow either.

- **`PRD.md`:** fix the code. Ask the user before changing a requirement.
- **`TDD.md` and `DESIGN.md`:** fix whichever is wrong, and say which one you changed and why.

# plan

A CLI and agent skill for managing implementation plans in Markdown.

Break work into phases with actionable tasks, acceptance criteria, and a review process. Keep progress in `PLAN.md` across sessions and agents.

## Installation

Download the binary from [Releases](https://github.com/jruz/plan/releases).

### Agent skill

Install the bundled skill for your coding agent:

```sh
plan skill install --claude
plan skill install --codex
```

Or use a custom skills directory:

```sh
plan skill install --path ~/.pi/agent/skills
```

## Getting started

Ask your agent to create a plan using the `plan-md` skill.

Choose who reviews each phase:

- `human` — You review and approve.
- `orchestrator` — The coordinating agent reviews the work.
- `agent` — An independent agent reviews the work.

See [PLAN.example.md](PLAN.example.md) for a complete example.

Run `plan --help` to explore available commands.

## Licence

Licensed under the [EUPL 1.2](LICENSE).

---
name: plan-md
description: Create and maintain phased implementation plans in PLAN.md.
---

# Plan

Keep `PLAN.md` at the workspace root and out of version control.

## Format

```markdown
# PLAN

## Phase 1: Outcome

### Todolist

- [ ] Complete one action.

### Acceptance Criteria

- [ ] Verify the outcome.
- [ ] `just check` passes.
- [ ] `just test` passes.
- [ ] `slop-detector` passes.
- [ ] Stage the phase changes for review.
- [ ] Commit the changes after review approval.

## Blocker
```

## Planning

- Define phases as independently verifiable outcomes.
- Number phases sequentially from 1.
- Keep each todo short and actionable.
- Agree with the user on how to verify each phase.
- Prefer integration tests when practical.
- `just check` must pass for every phase.
- `just test` must pass for every phase.
- `slop-detector` must pass for every phase.
- Run `plan check` after creating or editing the plan.

## Implementation

- Work on the first unchecked todo.
- Mark each todo complete immediately.
- Update the plan when requirements change.
- Leave unrelated files and hunks unstaged.
- Commit only after review approval.
- Wait for review before starting the next phase.

## Blockers

- Keep `## Blocker` empty until work is blocked.
- Record what failed and what the user needs to resolve.
- Stop work until the blocker is cleared.

## CLI

- Run `plan <command> --help` for command options.
- Run `plan check` for a validation report.
- Run `plan check --json-schema` for its JSON Schema.
- Run `plan fix` to make a plan conform.
- Run `plan insert` to add a phase.
- Run `plan move` to reorder a phase.
- Run `plan prune` to remove completed phases.
- Run `plan prune --todos` to also remove checked todos from unfinished phases.
- `--todos` keeps the last todo in any unfinished phase with only checked todos.
- Run `plan remove` to remove a phase.
- Run `plan version` to show version information.
- Preview destructive commands with `--dry-run`.

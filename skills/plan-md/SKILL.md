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
- Include the exact staging and commit criteria shown above in every phase.
- Mark missing staging and commit criteria complete when repairing a completed phase.
- Verify the other acceptance criteria before staging the phase changes for review.
- Leave unrelated files and hunks unstaged.
- Commit only after review approval.
- Wait for review before starting the next phase.

## Blockers

- Keep `## Blocker` empty until work is blocked.
- Record what failed and what the user needs to resolve.
- Stop work until the blocker is cleared.

## CLI

- Run `plan <command> --help` for command options.
- Run `plan check --json` for a machine-readable validation report.
- Run `plan check --json-schema` for its JSON Schema.
- Run `plan fix --dry-run` to preview a rebuilt plan.
- Review the result before running `plan fix`.
- Running `plan fix` discards unrecognized content and backs up the original.
- Preview destructive commands with `--dry-run`.
- Restore the printed snapshot to undo an applied edit.

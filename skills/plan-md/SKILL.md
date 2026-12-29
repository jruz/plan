---
name: plan-md
description: Create and maintain phased implementation plans in PLAN.md.
---

# Plan

Keep `PLAN.md` at the workspace root and out of version control.
Use `plan example` for the canonical format.

## Reviewer

Set `reviewer` in the plan front matter: `human` | `orchestrator` | `agent`

### Human

- The user reviews and approves.
- After approval agent commits and asks for confirmation to push

### Orchestrator

- The main coordinating agent reviews the worker changes and approves.
- The main coordinating agent makes the commit, no push

### Agent

- Run one independent review per phase.
- The main coordinating agent accepts only findings that demonstrate a failure of the phase requirements or actual usage.
- Assign accepted fixes to a fresh worker.
- The main coordinating agent verifies the fixes and commits without another reviewer pass.
- Do not push.

## Plan

- Must respect the format
- Update the plan as requirements change.

### Phases

- Number sequential phases from 1.
- Split independent work into parallel siblings: `1` → `2.1` and `2.2` → `3`.
- Start each group at minor 1 and increment without gaps.
- Never mix a whole phase with siblings of the same major number.
- Use only one level of grouping.
- Should have a verifiable outcome
- Must be cohesive unit of work truly distinct from another

### Parallel execution

- Start each sibling from the same commit in a separate Git worktree.
- Copy the ignored plan into each worktree.
- Dispatch a fresh worker per sibling concurrently with its full phase ID.
- Only the coordinator updates the main plan from worker reports.
- Review and commit each sibling separately using the selected reviewer.
- Integrate approved commits in minor order.
- Verify the combined changes before starting the next major phase.

### Todolist

- Keep each todo short and actionable.
- No implementation details
- Should describe the public contract
- No micromanagement

### Acceptance criteria

- Verify the phase through actual usage with tools such as `vhs`, `chrome-cli`, Playwright, or computer use.
- Verification can be in the shape of integration tests or manual tests
- If integration tests are used they must verify public contract not implementation details
- `just fix check` passes.
- `just test` passes.
- `just playwright` passes when relevant.
- `slop-detector` passes.

## Phase workflow

1. The main coordinating agent assigns the phase to a fresh worker.
2. The worker implements the phase and marks each todo complete as it is done.
3. If integration tests are required implement them
4. Run the phase's verification commands.
5. Stage the phase changes.

## Blockers

- When blocked, record what failed and what is needed to continue.
- An unresolved blocker stops the entire plan, including all workers.
- Resume only after the blocker is resolved.
- Report the blocker to the user or coordinating agent.
- Keep `## Blocker` empty when the issue is resolved

## CLI

- Use `plan --help` to list commands.
- Use `plan <command> --help` for command options.
- Use `plan reviewer <value>` to change the reviewer.
- Use `plan insert 2.2 <title>` to split phase 2 or insert a sibling.
- Use `plan move 2 3` to move a whole group.
- Use `plan move 2.2 2.1` to reorder siblings.
- Use `plan remove 2.1` to remove one sibling.
- Use `plan check` to verify the format.
- Use `plan fix` to repair a plan.
- Preview changes with `--dry-run`.

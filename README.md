# plan

CLI for operating on a `PLAN.md` file.

## Check a plan

Use [PLAN.example.md](PLAN.example.md) as a reference for your own `PLAN.md`.

```sh
plan check
```

`plan check` reads `PLAN.md` in the current directory without changing it. It exits silently on success. On the first structural error it prints `PLAN.md:line: message` to stderr and exits with status 1.

The checker requires:

- A `# PLAN` heading.
- Sequential `## Phase N: <title>` headings starting at 1.
- A `### Todolist` section in each phase.
- A `### Acceptance Criteria` section in each phase.
- Non-empty checklists using single-line `- [ ]` or `- [x]` items.
- A final `## Blocker` section, even if the plan has no phases.
- No other content outside the blocker section.

## Remove completed phases

```sh
plan prune --dry-run
plan prune
```

`plan prune` removes a phase only when every item in both its Todolist and Acceptance Criteria is checked. It renumbers the remaining phase headings starting at 1 without changing references in prose. Invalid plans and plans with nothing to prune are left untouched.

`--dry-run` prints the proposed `PLAN.md` without writing it. A real edit saves the original in `.plan/` with a UTC timestamp and prints the backup path. The CLI creates `.plan/.gitignore` to keep snapshots out of Git.

To restore, copy the saved snapshot over `PLAN.md`. If the backup cannot be saved, the CLI leaves the plan untouched.

## Insert a phase

```sh
plan insert 2 "New phase" --dry-run
plan insert 2 "New phase"
plan insert 2 --from phase.md
```

Positions start at 1. Use the position after the last phase to append. Later headings are renumbered, but references in prose stay unchanged.

Pass a title to generate a starter phase. Use `--from` instead to import a Markdown file containing a single `## Phase N: <title>` section. The source file is left untouched and the imported heading gets its number from the destination position.

`--dry-run` prints the proposed plan without writing a backup. Applying an insertion saves the original in `.plan/` before replacing `PLAN.md`.

## Move a phase

```sh
plan move 1 3 --dry-run
plan move 1 3
```

Both positions refer to existing phases and start at 1. `plan move 1 3` places the first phase at position 3 and shifts the intervening phases up. Only the affected heading numbers change; phase contents and references in prose stay intact.

`--dry-run` prints the proposed plan without writing it. Applying a move saves the original in `.plan/` before replacing `PLAN.md`. Moving a phase to its current position produces no output and creates no backup.

## Remove a phase

```sh
plan remove 2 --dry-run
plan remove 2
```

The position refers to an existing phase and starts at 1. Later headings are renumbered, but references in prose stay unchanged.

`--dry-run` prints the proposed plan without writing it. Applying a removal saves the original in `.plan/` before replacing `PLAN.md`.

## Licence

Licensed under the [EUPL 1.2](LICENSE).

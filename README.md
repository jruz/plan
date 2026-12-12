# plan

CLI for working with `PLAN.md` files.

See [PLAN.example.md](PLAN.example.md) for the plan format.

## Review mode

Start PLAN.md with:

```yaml
---
mode: interactive
---
```

Use `plan example --mode unattended` for independent agent review.
Preview a switch with `plan mode unattended --dry-run`.
Run `plan mode interactive` to return to user review.

Switching resets pending approvals and preserves completed phases.
The CLI checks the checklist. The plan skill coordinates reviews and commits.

## Check a plan

```sh
plan check
```

Report version 3 includes the mode or null when unavailable. Use `--json` for machine-readable diagnostics or `--json-schema` for the report schema.

## Fix a plan

```sh
plan fix --dry-run
plan fix
```

Review the preview before applying changes. Unrecognized content is discarded and the original plan is backed up.

## Insert a phase

```sh
plan insert 2 "New phase"
plan insert 2 --from phase.md
```

## Move a phase

```sh
plan move 1 3
```

## Remove a phase

```sh
plan remove 2
```

## Remove completed phases

```sh
plan prune
```

Use `--dry-run` to preview changes. Applied changes are backed up before writing.

## Licence

Licensed under the [EUPL 1.2](LICENSE).

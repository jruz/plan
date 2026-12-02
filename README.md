# plan

CLI for working with `PLAN.md` files.

See [PLAN.example.md](PLAN.example.md) for the plan format.

## Check a plan

```sh
plan check
```

Use `--json` for machine-readable diagnostics or `--json-schema` for the report schema.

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

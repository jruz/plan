# Agent instructions

`template-rs` is a minimal Rust CLI template using Clap.

## Architecture

- `src/main.rs`: entrypoint, argument parsing, and command dispatch.
- `src/commands/`: one thin module per command.
- `src/core/`: business logic.
- `src/libs/`: self-contained units that could be extracted into their own crate.
- `src/utils/`: small generic helpers.
- `src/commands/version.rs`: version metadata and the version command.
- `build.rs`: Git revision and build timestamp with typed errors using `thiserror`.
- `tests/main.rs`: integration test entrypoint.
- `tests/commands/`: tests that run the binary, one file per command.
- `tests/utils/`: shared test helpers.

## Layers

- `main.rs` calls `commands` and `utils`.
- `commands` calls `core` and `utils`.
- `core` calls `libs` and `utils`.
- `libs` calls `utils`.
- `utils` calls nothing.
- `just rust::architecture-check` enforces these rules with `scripts/architecture-check.nu`.

## Development

- Use `justfile` and `.just/` recipes for development tasks.
- Run Cargo commands through `sandbox`.
- `just check` validates code after changes.
- `just test` runs tests after changes.
- `slop-detector` checks for anti-patterns after changes.

## Project plans

Use the local build to check and repair `PLAN.md` files across projects and worktrees under `~/dev/projects`.

- `just projects-plan check`
- `just projects-plan fix --dry-run`
- `just projects-plan fix`

## Commit titles

- Use the command name as the area for command-specific changes, such as `Fix`, `Check`, `Prune`, `Example`, `Skill`, etc.
- Use `Plan` as the area for changes spanning multiple commands or the plan format.
- Do not prefix component areas with `Plan`.

## CLI safety

- Provide a `--dry-run` flag on every destructive command.
- Show what would change without applying any changes in dry-run mode.
- Back up `PLAN.md` before any command replaces it.

## Skill

- `skills/plan-md/` is the source of truth for the global `plan-md` skill.
- Update the skill whenever a command or the PLAN.md format changes.
- `just skill-sync` replaces the global copy with this one.

## Configuration tools

- `just tools::check` validates configuration changes.
- `just tools::fix` formats configuration.
- `.tools/` provides a separate Nix shell for local configuration checks.
- `just check` and CI exclude these configuration checks.

## Release

- `just release bump <patch|minor|major>` starts a Woodpecker release using the Cargo version on `origin/main`.
- Retry the same Woodpecker run to resume an interrupted publication without bumping the version again.
- `just release delete <tag>` deletes a published release and its tag.
- `just nushell::test` discovers all Nushell tests including release regressions.

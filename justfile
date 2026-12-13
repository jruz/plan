mod rust '.just/rust.just'
mod just '.just/just.just'
mod oxfmt '.just/oxfmt.just'
mod git '.just/git.just'
mod tools '.just/tools.just'

check:
    just just::fmt-check
    just oxfmt::fmt-check
    just nushell::check
    just rust::check

fix:
    just just::fmt-fix
    just oxfmt::fmt-fix
    just nushell::fix
    just rust::fix

setup:
    direnv allow
    just git::hooks-setup

install:
    just rust::install

test:
    just rust::test
    just nushell::test

run *ARGS='':
    just rust::run {{ ARGS }}

[positional-arguments]
projects-plan +ARGS:
    just rust::build-host
    nu scripts/projects-plan.nu "$@"

example-generate:
    #!/usr/bin/env nu
    let temporary = (^mktemp --tmpdir=. .PLAN.example.XXXXXXXX | str trim)
    ^sandbox cargo run --quiet -- example out> $temporary
    ^chmod 0644 $temporary
    mv --force $temporary PLAN.example.md

skill-sync:
    rsync \
        --archive \
        --delete \
        --verbose \
        skills/plan-md/ \
        ~/dev/projects/agent-config/skills/plan-md/

[positional-arguments]
release +ARGS:
    nu scripts/release.nu "$@"

mod nushell '.just/nushell.just'

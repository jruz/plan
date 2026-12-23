use std/assert

def test-projects-plan []: nothing -> nothing {
    ^just rust::build-host
    let home = mktemp --directory
    $env.HOME = $home
    let root = $home | path join dev projects
    let worktree = $root | path join 'project name' main
    let backup = $root | path join project.bkp
    mkdir $worktree $backup
    let file = $worktree | path join PLAN.md
    let original = (open --raw PLAN.example.md
        | str replace '- [ ] Stage the phase changes for review.' '')
    $original | save $file
    cp PLAN.example.md ($root | path join PLAN.md)
    cp $file ($backup | path join PLAN.md)

    let check = (^nu scripts/projects-plan.nu check | complete)
    assert equal $check.exit_code 1
    assert ($check.stderr | str contains $file)
    assert ($check.stderr | str contains 'Checked 2 plans: 1 failed')

    let preview = (^nu scripts/projects-plan.nu fix --dry-run | complete)
    assert equal $preview.exit_code 0
    assert ($preview.stderr | str contains '+- [ ] Stage the phase changes for review.')
    assert equal (open --raw $file) $original
    assert not ($worktree | path join .plan | path exists)

    let applied = ^nu scripts/projects-plan.nu fix
    assert ($applied | str contains '1 changed')
    assert ($applied | str contains 'Backup:')
    let repeated = ^nu scripts/projects-plan.nu fix
    assert ($repeated | str contains '0 changed')
    rm --recursive --permanent $home
}

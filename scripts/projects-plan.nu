use std/log

const PROJECTS_ROOT = $nu.home-dir | path join dev projects

def plans []: nothing -> list<string> {
    let files = (^fd --no-ignore --type file --max-depth 3 --absolute-path
        --exclude '*.bkp' --exclude '*.bak' --exclude backup --exclude backups
        --show-errors --print0 '^PLAN\.md$' $PROJECTS_ROOT)
    $files | split row (char nul) | where $it != '' | sort
}

def run-plan [file: path, ...args: string]: nothing -> record {
    cd ($file | path dirname)
    let result = (^$env.PLAN_BIN ...$args | complete)
    if ($result.stderr | is-not-empty) {
        log error $"($file)\n($result.stderr)"
    }
    $result
}

def validate [files: list<string>]: nothing -> int {
    mut failed = 0
    for file in $files {
        if (run-plan $file check).exit_code != 0 {
            $failed += 1
        }
    }
    log info $"Checked ($files | length) plans: ($failed) failed"
    $failed
}

def --env use-build []: nothing -> nothing {
    let name = ^just --justfile .just/rust.just --evaluate host-binary
    $env.PLAN_BIN = ($name | str trim | path expand)
}

# Validate workspace, project and worktree plans
def "main check" []: nothing -> nothing {
    use-build
    if (validate (plans)) > 0 {
        exit 1
    }
}

def preview [file: path, proposed: string]: nothing -> bool {
    let diff = ($proposed | ^diff --unified --label $file --label proposed $file - | complete)
    if $diff.exit_code != 1 {
        log error $"($file): ($diff.stderr)"
        return false
    }
    log info $"\n($diff.stdout)"
    true
}

# Repair plans and validate the results
def "main fix" [
    --dry-run # Show diffs without writing
]: nothing -> nothing {
    use-build
    let files = plans
    let flags = if $dry_run { [--dry-run] } else { [] }
    mut failed = 0
    mut changed = 0
    for file in $files {
        let result = run-plan $file fix ...$flags
        if $result.exit_code != 0 {
            $failed += 1
            continue
        }
        if ($result.stdout | is-empty) {
            continue
        }
        if $dry_run {
            if not (preview $file $result.stdout) {
                $failed += 1
                continue
            }
        } else {
            print $file
            print --no-newline $result.stdout
        }
        $changed += 1
    }
    let label = if $dry_run { 'would change' } else { 'changed' }
    print $"Of ($files | length) plans: ($changed) ($label), ($failed) failed"
    if not $dry_run and (validate $files) > 0 {
        exit 1
    }
    if $failed > 0 {
        exit 1
    }
}

# Manage project plans
def main []: nothing -> string {
    help main
}

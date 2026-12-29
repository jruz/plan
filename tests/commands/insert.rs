use std::{fs, path, process};

use crate::utils::binary::{stderr, stdout};

const REFERENCE: &str = include_str!("../../PLAN.example.md");
const FRAGMENT: &str = "## Phase 42: Import me\n\n### Todolist\n\n- [x] Draft the change.\n\n### Acceptance Criteria\n\n- [ ] Test the change.\n- [ ] Stage the phase changes for review.\n- [ ] Commit the changes after review approval.";

fn run(root: &path::Path, arguments: &[&str]) -> process::Output {
    process::Command::new(env!("CARGO_BIN_EXE_plan"))
        .current_dir(root)
        .args(arguments)
        .output()
        .expect("run plan command")
}

fn headings(source: &str) -> Vec<&str> {
    source
        .lines()
        .filter(|line| line.starts_with("## Phase "))
        .collect()
}

#[test]
fn inserts_before_between_and_after_existing_phases() {
    let directory = tempfile::tempdir().expect("create test directory");
    let root = directory.path();
    let file = root.join("PLAN.md");
    for (position, expected) in [
        (
            "1",
            [
                "## Phase 1: Starter",
                "## Phase 2: Search products",
                "## Phase 3: Filter search results",
            ],
        ),
        (
            "2",
            [
                "## Phase 1: Search products",
                "## Phase 2: Starter",
                "## Phase 3: Filter search results",
            ],
        ),
        (
            "3",
            [
                "## Phase 1: Search products",
                "## Phase 2: Filter search results",
                "## Phase 3: Starter",
            ],
        ),
    ] {
        fs::write(&file, REFERENCE).expect("write input plan");
        let preview = run(root, &["insert", position, "Starter", "--dry-run"]);
        let diagnostic = stderr(&preview);
        assert!(preview.status.success(), "{diagnostic}");
        let proposed = stdout(&preview);
        assert!(proposed.contains("- [ ] Stage the phase changes for review."));
        assert!(proposed.contains("- [ ] Commit the changes after review approval."));
        let actual = headings(&proposed);
        assert_eq!(actual, expected);
        let unchanged = fs::read_to_string(&file).expect("read unchanged plan");
        assert_eq!(unchanged, REFERENCE);
        let backups = root.join(".plan");
        assert!(!backups.exists());
    }
}

#[test]
fn imports_a_phase_and_keeps_the_original_backup() {
    let directory = tempfile::tempdir().expect("create test directory");
    let root = directory.path();
    let file = root.join("PLAN.md");
    let fragment = root.join("phase.md");
    fs::write(&file, REFERENCE).expect("write input plan");
    fs::write(&fragment, FRAGMENT).expect("write phase fragment");
    let preview = run(root, &["insert", "2", "--from", "phase.md", "--dry-run"]);
    let diagnostic = stderr(&preview);
    assert!(preview.status.success(), "{diagnostic}");
    let proposed = stdout(&preview);
    let expected_phase = FRAGMENT.replacen("## Phase 42:", "## Phase 2:", 1);
    assert!(proposed.contains(&expected_phase));
    assert!(proposed.contains("## Phase 3: Filter search results"));

    let applied = run(root, &["insert", "2", "--from", "phase.md"]);
    let apply_diagnostic = stderr(&applied);
    assert!(applied.status.success(), "{apply_diagnostic}");
    let actual = fs::read_to_string(&file).expect("read updated plan");
    assert_eq!(actual, proposed);
    let unchanged = fs::read_to_string(fragment).expect("read unchanged fragment");
    assert_eq!(unchanged, FRAGMENT);
    let message = stdout(&applied);
    let backup = message
        .trim_end()
        .strip_prefix("Backup: ")
        .expect("backup path");
    let original = fs::read_to_string(backup).expect("read backup");
    assert_eq!(original, REFERENCE);
    let checked = run(root, &["check"]);
    let check_diagnostic = stderr(&checked);
    assert!(checked.status.success(), "{check_diagnostic}");
}

#[test]
fn rejects_import_without_required_criteria() {
    let directory = tempfile::tempdir().expect("directory");
    let root = directory.path();
    let file = root.join("PLAN.md");
    let fragment = root.join("phase.md");
    fs::write(&file, REFERENCE).expect("write plan");
    let invalid = FRAGMENT.replace(
        "- [ ] Commit the changes after review approval.",
        "- [ ] Commit later.",
    );
    fs::write(fragment, invalid).expect("write fragment");
    let output = run(root, &["insert", "2", "--from", "phase.md"]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("Commit the changes after review approval."));
    assert_eq!(fs::read_to_string(file).expect("read plan"), REFERENCE);
    assert!(!root.join(".plan").exists());
}

#[test]
fn rejects_invalid_positions_and_inputs_without_writing() {
    let directory = tempfile::tempdir().expect("create test directory");
    let root = directory.path();
    let file = root.join("PLAN.md");
    let fragment = root.join("phase.md");
    fs::write(&file, REFERENCE).expect("write input plan");
    let extra = format!("{FRAGMENT}\n\n---\n\n{FRAGMENT}\n");
    fs::write(fragment, extra).expect("write multiple phases");
    let cases: &[&[&str]] = &[
        &["insert", "0", "Starter"],
        &["insert", "4", "Starter"],
        &["insert", "1"],
        &["insert", "1", "line\nbreak"],
        &["insert", "2", "--from", "phase.md"],
        &["insert", "2", "Starter", "--from", "phase.md"],
        &["insert", "2", "--from", "missing.md"],
    ];
    for args in cases {
        let output = run(root, args);
        assert!(!output.status.success(), "unexpected success: {args:?}");
        let unchanged = fs::read_to_string(&file).expect("read unchanged plan");
        assert_eq!(unchanged, REFERENCE);
        let backups = root.join(".plan");
        assert!(!backups.exists());
    }
}

#[test]
fn parallel_groups_survive_plan_edits() {
    let directory = tempfile::tempdir().expect("create test directory");
    let root = directory.path();
    let file = root.join("PLAN.md");
    fs::write(&file, REFERENCE).expect("write input plan");
    for args in [
        &["insert", "2.2", "Sort"][..],
        &["insert", "2.1", "Page"],
        &["move", "2.3", "2.1"],
        &["remove", "2.2"],
        &["move", "2", "1"],
        &["fix"],
        &["check"],
    ] {
        let output = run(root, args);
        assert!(output.status.success(), "{args:?}: {}", stderr(&output));
    }
    let edited = fs::read_to_string(&file).expect("read plan");
    assert_eq!(
        headings(&edited),
        [
            "## Phase 1.1: Sort",
            "## Phase 1.2: Filter search results",
            "## Phase 2: Search products"
        ]
    );
    for invalid in ["1", "1.4", "1.1", "1.0", "1.2.1"] {
        let broken = edited.replace("1.2:", &format!("{invalid}:"));
        fs::write(&file, broken).expect("write invalid plan");
        let output = run(root, &["check"]);
        assert!(!output.status.success(), "{invalid}");
    }
}

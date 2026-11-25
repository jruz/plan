use std::{fs, path, process};

use crate::utils::binary::{stderr, stdout};

const REFERENCE: &str = include_str!("../../PLAN.example.md");
const FIRST: &str = "## Phase 1: Explain validation";
const SECOND: &str = "## Phase 2: Add troubleshooting guidance";

fn run(root: &path::Path, arguments: &[&str]) -> process::Output {
    process::Command::new(env!("CARGO_BIN_EXE_plan"))
        .current_dir(root)
        .args(arguments)
        .output()
        .expect("run plan command")
}

#[test]
fn removes_a_phase_renumbers_later_phases_and_backs_up_the_original() {
    let directory = tempfile::tempdir().expect("create test directory");
    let root = directory.path();
    let file = root.join("PLAN.md");
    fs::write(&file, REFERENCE).expect("write input plan");
    let (prefix, phases) = REFERENCE.split_once(FIRST).expect("first phase");
    let (_, rest) = phases.split_once(SECOND).expect("second phase");
    let expected = format!("{prefix}## Phase 1: Add troubleshooting guidance{rest}");

    let preview = run(root, &["remove", "1", "--dry-run"]);
    assert!(preview.status.success(), "{}", stderr(&preview));
    assert_eq!(stdout(&preview), expected);
    assert_eq!(fs::read_to_string(&file).expect("read plan"), REFERENCE);
    assert!(!root.join(".plan").exists());

    let applied = run(root, &["remove", "1"]);
    assert!(applied.status.success(), "{}", stderr(&applied));
    assert_eq!(
        fs::read_to_string(&file).expect("read updated plan"),
        expected
    );
    let message = stdout(&applied);
    let backup = message
        .trim_end()
        .strip_prefix("Backup: ")
        .expect("backup path");
    assert_eq!(fs::read_to_string(backup).expect("read backup"), REFERENCE);
    let checked = run(root, &["check"]);
    assert!(checked.status.success(), "{}", stderr(&checked));
}

#[test]
fn removes_the_last_phase_without_renumbering_earlier_phases() {
    let directory = tempfile::tempdir().expect("create test directory");
    let root = directory.path();
    let file = root.join("PLAN.md");
    fs::write(&file, REFERENCE).expect("write input plan");
    let (prefix, rest) = REFERENCE.split_once(SECOND).expect("second phase");
    let (_, blocker) = rest.split_once("## Blocker").expect("blocker");
    let expected = format!("{prefix}## Blocker{blocker}");

    let preview = run(root, &["remove", "2", "--dry-run"]);
    assert!(preview.status.success(), "{}", stderr(&preview));
    assert_eq!(stdout(&preview), expected);
}

#[test]
fn rejects_invalid_positions_and_invalid_plans_without_writing() {
    let directory = tempfile::tempdir().expect("create test directory");
    let root = directory.path();
    let file = root.join("PLAN.md");
    let malformed = REFERENCE.replace(SECOND, "## Phase 3: Skipped a position");
    let cases = [
        (REFERENCE, "0", "invalid value"),
        (REFERENCE, "3", "removal position 3 is out of range"),
        (malformed.as_str(), "1", "expected `## Phase 2:"),
    ];
    for (source, position, diagnostic) in cases {
        fs::write(&file, source).expect("write input plan");
        let output = run(root, &["remove", position]);
        assert!(!output.status.success());
        assert!(stderr(&output).contains(diagnostic), "{}", stderr(&output));
        assert_eq!(
            fs::read_to_string(&file).expect("read unchanged plan"),
            source
        );
        assert!(!root.join(".plan").exists());
    }
}

use crate::utils::binary::stdout;
use std::{fs, path, process};

fn run(root: &path::Path, args: &[&str]) -> process::Output {
    process::Command::new(env!("CARGO_BIN_EXE_plan"))
        .current_dir(root)
        .args(args)
        .output()
        .expect("run plan")
}

#[test]
fn switches_reviewer_without_changing_phase_content() {
    let directory = tempfile::tempdir().expect("directory");
    let root = directory.path();
    let file = root.join("PLAN.md");
    let source = include_str!("../../PLAN.example.md");
    fs::write(&file, source).expect("write");
    let preview = run(root, &["reviewer", "agent", "--dry-run"]);
    let proposed = stdout(&preview);
    let expected = source.replacen("reviewer: human", "reviewer: agent", 1);
    assert_eq!(proposed, expected);
    assert_eq!(fs::read_to_string(&file).expect("read"), source);
    assert!(run(root, &["reviewer", "agent"]).status.success());
    assert_eq!(fs::read_to_string(&file).expect("read"), proposed);
    assert!(root.join(".plan").exists());
    assert!(run(root, &["insert", "3", "More"]).status.success());
    let check = run(root, &["check", "--json"]);
    assert!(check.status.success());
    assert!(stdout(&check).contains("\"reviewer\":\"agent\""));
    assert!(run(root, &["reviewer", "human"]).status.success());
}

#[test]
fn rejects_missing_and_invalid_reviewers() {
    let directory = tempfile::tempdir().expect("directory");
    let root = directory.path();
    let file = root.join("PLAN.md");
    for prefix in ["", "---\nreviewer: unknown\n---\n", "---\n---\n"] {
        let source = format!("{prefix}# PLAN\n\n## Blocker\n");
        fs::write(&file, &source).expect("write");
        assert!(!run(root, &["check"]).status.success());
        if !prefix.is_empty() {
            assert!(!run(root, &["fix"]).status.success());
            assert_eq!(fs::read_to_string(&file).expect("read"), source);
        }
    }
}

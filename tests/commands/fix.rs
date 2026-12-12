use std::{fs, path, process};

use crate::utils::binary::{stderr, stdout};

fn run(root: &path::Path, args: &[&str]) -> process::Output {
    process::Command::new(env!("CARGO_BIN_EXE_plan"))
        .current_dir(root)
        .args(args)
        .output()
        .expect("run plan")
}

fn assert_fixture(source: &str, expected: &str) {
    let directory = tempfile::tempdir().expect("directory");
    let root = directory.path();
    let file = root.join("PLAN.md");
    fs::write(&file, source).expect("write");
    let preview = run(root, &["fix", "--dry-run"]);
    assert!(preview.status.success(), "{}", stderr(&preview));
    assert_eq!(stdout(&preview), expected);
    assert_eq!(fs::read(&file).expect("read"), source.as_bytes());
    assert!(!root.join(".plan").exists());
}

#[test]
fn fixes_generic_sections_and_discards_incomplete_candidates() {
    assert_fixture(
        include_str!("../fixtures/fix/generic.input.md"),
        include_str!("../fixtures/fix/generic.expected.md"),
    );
}

#[test]
fn classifies_nested_acceptance_headings_by_scope() {
    assert_fixture(
        include_str!("../fixtures/fix/nested.input.md"),
        include_str!("../fixtures/fix/nested.expected.md"),
    );
}

#[test]
fn preserves_inline_whitespace_when_flattening() {
    assert_fixture(
        include_str!("../fixtures/fix/whitespace.input.md"),
        include_str!("../fixtures/fix/whitespace.expected.md"),
    );
}

#[test]
fn preserves_multiline_task_status_and_nested_content() {
    assert_fixture(
        include_str!("../fixtures/fix/multiline.input.md"),
        include_str!("../fixtures/fix/multiline.expected.md"),
    );
}

#[test]
fn strict_check_rejects_nested_tasks() {
    let source = "---\nmode: interactive\n---\n\n# PLAN\n\n## Phase 1: Work\n\n### Todolist\n\n- [x] Parent\n  - [ ] Child\n\n### Acceptance Criteria\n\n- [x] Verified\n\n## Blocker\n";
    let directory = tempfile::tempdir().expect("directory");
    let root = directory.path();
    let file = root.join("PLAN.md");
    fs::write(&file, source).expect("write");
    assert!(!run(root, &["check"]).status.success());
}

#[test]
fn fixes_representative_legacy_plan() {
    assert_fixture(
        include_str!("../fixtures/fix/legacy.input.md"),
        include_str!("../fixtures/fix/legacy.expected.md"),
    );
}

#[test]
fn fixes_acceptance_alias_and_multiline_tasks() {
    assert_fixture(
        include_str!("../fixtures/fix/acceptance.input.md"),
        include_str!("../fixtures/fix/acceptance.expected.md"),
    );
}

#[test]
fn fixes_alphanumeric_phase_numbers() {
    assert_fixture(
        include_str!("../fixtures/fix/alphanumeric.input.md"),
        include_str!("../fixtures/fix/alphanumeric.expected.md"),
    );
}

#[test]
fn fixes_top_level_steps() {
    assert_fixture(
        include_str!("../fixtures/fix/steps.input.md"),
        include_str!("../fixtures/fix/steps.expected.md"),
    );
}

#[test]
fn fixes_separate_lists_and_collects_extra_subsection_tasks() {
    assert_fixture(
        include_str!("../fixtures/fix/separate-lists.input.md"),
        include_str!("../fixtures/fix/separate-lists.expected.md"),
    );
}

#[test]
fn rebuilds_old_format_and_collects_subsection_checklists() {
    assert_fixture(
        include_str!("../fixtures/fix/old-format.input.md"),
        include_str!("../fixtures/fix/old-format.expected.md"),
    );
}

#[test]
fn extracts_other_sections_without_leaking_blocker_checklists() {
    assert_fixture(
        include_str!("../fixtures/fix/other-sections.input.md"),
        include_str!("../fixtures/fix/other-sections.expected.md"),
    );
}

#[test]
fn discards_incomplete_phases() {
    assert_fixture(
        include_str!("../fixtures/fix/incomplete.input.md"),
        include_str!("../fixtures/fix/incomplete.expected.md"),
    );
}

#[test]
fn adds_only_missing_review_criteria_as_unchecked() {
    let source = "# PLAN\n\n## Phase 1: Work\n\n### Todolist\n\n- [ ] Done.\n\n### Acceptance Criteria\n\n- [x] Stage the phase changes for review.\n- [x] Verified.\n\n## Blocker\n";
    let expected = "---\nmode: interactive\n---\n\n# PLAN\n\n## Phase 1: Work\n\n### Todolist\n\n- [ ] Done.\n\n### Acceptance Criteria\n\n- [x] Stage the phase changes for review.\n- [x] Verified.\n- [ ] Obtain user approval.\n- [ ] Commit the changes after review approval.\n\n## Blocker\n";
    let directory = tempfile::tempdir().expect("directory");
    let root = directory.path();
    let file = root.join("PLAN.md");
    fs::write(&file, source).expect("write");
    let fixed = run(root, &["fix"]);
    assert!(fixed.status.success(), "{}", stderr(&fixed));
    assert_eq!(fs::read_to_string(&file).expect("read"), expected);
    assert!(run(root, &["check"]).status.success());
    assert!(run(root, &["prune"]).status.success());
    assert_eq!(fs::read_to_string(&file).expect("read"), expected);
}

#[test]
fn preserves_existing_criteria_for_completed_phases() {
    let source = "# PLAN\n\n## Phase 1: Work\n\n### Todolist\n\n- [x] Done.\n\n### Acceptance Criteria\n\n- [x] Verified.\n\n## Blocker\n";
    let expected = "---\nmode: interactive\n---\n\n# PLAN\n\n## Phase 1: Work\n\n### Todolist\n\n- [x] Done.\n\n### Acceptance Criteria\n\n- [x] Verified.\n\n## Blocker\n";
    assert_fixture(source, expected);
}

#[test]
fn retains_legacy_context_and_plain_acceptance_on_repeated_repairs() {
    let directory = tempfile::tempdir().expect("directory");
    let root = directory.path();
    let file = root.join("PLAN.md");
    let source = "---\nmax_iterations: 10\n---\n# Legacy\n\n## Goal\n\nKeep this ~~~ note.\n\n## Steps\n\n- [x] Done\n\n## Acceptance criteria\n\n- Check this\n";
    fs::write(&file, source).expect("write");
    let fixed = run(root, &["fix", "--keep-context"]);
    assert!(fixed.status.success(), "{}", stderr(&fixed));
    let output = fs::read_to_string(&file).expect("read");
    assert!(output.contains(source));
    assert!(output.contains("## Phase 1: Legacy"));
    assert!(output.contains("- [ ] Check this"));
    let shifted = output.replacen("# PLAN\n", "# PLAN\n\nExtra note.\n", 1);
    fs::write(&file, shifted).expect("move archive");
    for args in [&["fix"][..], &["fix", "--keep-context"], &["check"]] {
        let result = run(root, args);
        assert!(result.status.success(), "{}", stderr(&result));
        assert_eq!(fs::read_to_string(&file).expect("read"), output);
    }
}

#[test]
fn applies_repair_and_backs_up_original() {
    let source = include_str!("../fixtures/fix/old-format.input.md");
    let expected = include_str!("../fixtures/fix/old-format.expected.md");
    let directory = tempfile::tempdir().expect("directory");
    let root = directory.path();
    let file = root.join("PLAN.md");
    fs::write(&file, source).expect("write");
    let applied = run(root, &["fix"]);
    assert!(applied.status.success(), "{}", stderr(&applied));
    let message = stdout(&applied);
    let backup = message.trim().strip_prefix("Backup: ").expect("backup");
    assert_eq!(fs::read(backup).expect("snapshot"), source.as_bytes());
    assert_eq!(fs::read(&file).expect("read"), expected.as_bytes());
    let unchanged = run(root, &["fix"]);
    assert!(unchanged.status.success(), "{}", stderr(&unchanged));
    assert_eq!(stdout(&unchanged), "");
}

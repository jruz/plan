use std::{fs, path, process};

use crate::utils::binary::{stderr, stdout};

const REFERENCE: &str = include_str!("../../PLAN.example.md");

fn run(directory: &path::Path, arguments: &[&str]) -> process::Output {
    process::Command::new(env!("CARGO_BIN_EXE_plan"))
        .current_dir(directory)
        .args(arguments)
        .output()
        .expect("run plan command")
}

fn assert_prune(source: &str, expected: &str, success: bool) {
    let directory = tempfile::tempdir().expect("create test directory");
    let root = directory.path();
    let file = root.join("PLAN.md");
    fs::write(&file, source).expect("write plan");
    let output = run(root, &["prune"]);
    let diagnostic = stderr(&output);
    assert_eq!(output.status.success(), success, "{diagnostic}");
    let actual = fs::read_to_string(&file).expect("read plan");
    assert_eq!(actual, expected);
    if source == expected {
        let backups = root.join(".plan");
        assert!(!backups.exists());
    }
    if success {
        let checked = run(root, &["check"]);
        let check_diagnostic = stderr(&checked);
        assert!(checked.status.success(), "{check_diagnostic}");
    }
}

#[test]
fn removes_completed_phases_without_touching_other_text() {
    let (intro, rest) = REFERENCE.split_once("## Phase 1:").expect("first phase");
    let (_, open) = rest.split_once("## Phase 2:").expect("second phase");
    let source = REFERENCE.replace(
        "Let shoppers clear the category filter.",
        "See Phase 2 to clear the category filter.",
    );
    let open = open.replace(
        "Let shoppers clear the category filter.",
        "See Phase 2 to clear the category filter.",
    );
    let expected = format!("{intro}## Phase 1:{open}");
    assert_prune(&source, &expected, true);
    let crlf_source = source.replace('\n', "\r\n");
    let crlf_expected = expected.replace('\n', "\r\n");
    assert_prune(&crlf_source, &crlf_expected, true);
}

#[test]
fn keeps_phases_with_any_open_item() {
    let open_criterion =
        REFERENCE.replace("- [x] `just test` passes.", "- [ ] `just test` passes.");
    assert_prune(&open_criterion, &open_criterion, true);
    let open_todo = REFERENCE.replace(
        "- [x] Show matching products",
        "- [ ] Show matching products",
    );
    assert_prune(&open_todo, &open_todo, true);
}

#[test]
fn handles_all_phases_complete_or_invalid() {
    let all_complete = REFERENCE.replace("- [ ] ", "- [x] ");
    let (intro, _) = REFERENCE.split_once("## Phase 1:").expect("first phase");
    let expected = format!("{intro}## Blocker\n");
    assert_prune(&all_complete, &expected, true);
    assert_prune(&expected, &expected, true);
    let invalid = REFERENCE.replace("## Phase 2:", "## Phase 3:");
    assert_prune(&invalid, &invalid, false);
}

#[test]
fn dry_run_prints_the_same_plan_that_apply_writes() {
    let directory = tempfile::tempdir().expect("create test directory");
    let root = directory.path();
    let file = root.join("PLAN.md");
    let source = REFERENCE.replace('\n', "\r\n");
    fs::write(&file, &source).expect("write plan");
    let preview = run(root, &["prune", "--dry-run"]);
    let diagnostic = stderr(&preview);
    assert!(preview.status.success(), "{diagnostic}");
    let proposed = stdout(&preview);
    assert!(proposed.contains("## Phase 1: Filter search results"));
    assert!(!proposed.contains("## Phase 1: Search products"));
    let unchanged = fs::read_to_string(&file).expect("read original");
    assert_eq!(unchanged, source);
    let backups = root.join(".plan");
    assert!(!backups.exists());

    let first = apply_and_read_backup(root, &source, &["prune"]);
    let actual = fs::read_to_string(&file).expect("read updated plan");
    assert_eq!(actual, proposed);
    let ignore = backups.join(".gitignore");
    let rules = fs::read_to_string(ignore).expect("read ignore rules");
    assert_eq!(rules, "*\n");

    let second_source = REFERENCE.replace("## Blocker", "## Blocker\n\nUpdated blocker note.");
    fs::write(&file, &second_source).expect("write second plan");
    let second = apply_and_read_backup(root, &second_source, &["prune"]);
    assert_ne!(first, second);
    let first_contents = fs::read_to_string(first).expect("read first snapshot again");
    assert_eq!(first_contents, source);
}

fn apply_and_read_backup(root: &path::Path, source: &str, arguments: &[&str]) -> path::PathBuf {
    let output = run(root, arguments);
    let diagnostic = stderr(&output);
    assert!(output.status.success(), "{diagnostic}");
    let message = stdout(&output);
    let location = message
        .trim_end()
        .strip_prefix("Backup: ")
        .expect("backup path");
    let path = path::PathBuf::from(location);
    let root = root.canonicalize().expect("canonical root");
    let backups = root.join(".plan");
    assert_eq!(path.parent(), Some(backups.as_path()));
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .expect("snapshot name");
    let stem = name
        .strip_prefix("PLAN-")
        .and_then(|name| name.strip_suffix(".md"))
        .expect("snapshot filename format");
    let timestamp = stem.get(..20).expect("timestamp prefix");
    assert!(timestamp.contains('T'));
    assert!(timestamp.ends_with('Z'));
    let snapshot = fs::read_to_string(&path).expect("read snapshot");
    assert_eq!(snapshot, source);
    path
}

#[test]
fn todos_preview_and_apply_prune_checked_items_and_completed_phases() {
    let checked_todo = "- [x] Let shoppers filter search results by category.\n";
    let criterion = "- [x] Clearing the category filter restores the unfiltered search results.";
    let source = REFERENCE
        .replace(
            "- [ ] Let shoppers filter search results by category.\n",
            checked_todo,
        )
        .replace(
            "- [ ] Clearing the category filter restores the unfiltered search results.",
            criterion,
        )
        .replace('\n', "\r\n");
    let (intro, rest) = source.split_once("## Phase 1:").expect("first phase");
    let (_, open) = rest.split_once("## Phase 2:").expect("second phase");
    let checked_todo = checked_todo.replace('\n', "\r\n");
    let open = open.replace(&checked_todo, "");
    let expected = format!("{intro}## Phase 1:{open}");
    assert_todos_preview_and_apply(&source, &expected);
}

#[test]
fn todos_preserve_bare_cr_phase_boundaries_and_heading_indentation() {
    let (intro, phases) = REFERENCE.split_once("## Phase 1:").expect("first phase");
    let (complete, open) = phases.split_once("## Phase 2:").expect("second phase");
    let complete = complete.replace('\n', "\r");
    let open = open.replace("## Blocker", " ## Blocker");
    let open = open.replace('\n', "\r");
    let first_todo = "- [ ] Let shoppers filter search results by category.\r";
    let checked_todo = "- [x] Let shoppers filter search results by category.\r";
    let with_checked = open.replace(first_todo, checked_todo);
    let without_checked = open.replace(first_todo, "");
    let expected = format!("{intro} ## Phase 1:{without_checked}");
    let one_phase = format!("{intro} ## Phase 1:{with_checked}");
    assert_todos_preview_and_apply(&one_phase, &expected);

    let two_phases = format!("{intro}   ## Phase 1:{complete} ## Phase 2:{with_checked}");
    assert_todos_preview_and_apply(&two_phases, &expected);
}

fn assert_todos_preview_and_apply(source: &str, expected: &str) {
    let directory = tempfile::tempdir().expect("create test directory");
    let root = directory.path();
    let file = root.join("PLAN.md");
    fs::write(&file, source).expect("write plan");

    let preview = run(root, &["prune", "--todos", "--dry-run"]);
    let preview_diagnostic = stderr(&preview);
    assert!(preview.status.success(), "{preview_diagnostic}");
    assert_eq!(stdout(&preview), expected);
    assert_eq!(fs::read_to_string(&file).expect("read original"), source);
    assert!(!root.join(".plan").exists());

    apply_and_read_backup(root, source, &["prune", "--todos"]);
    assert_eq!(
        fs::read_to_string(&file).expect("read pruned plan"),
        expected
    );
    let checked = run(root, &["check"]);
    let diagnostic = stderr(&checked);
    assert!(checked.status.success(), "{diagnostic}");
}

#[test]
fn todos_preserve_unchecked_items_with_mixed_line_endings() {
    let directory = tempfile::tempdir().expect("create test directory");
    let root = directory.path();
    let file = root.join("PLAN.md");
    let open_phase = REFERENCE.replace("- [x] `just test` passes.", "- [ ] `just test` passes.");
    let original_todos = "- [x] Let shoppers search products by name.\n- [x] Show matching products in the results.\n";
    let kept_todos = "- [ ] Keep A\n- [ ] Keep B\n";
    let mixed_todos = format!("- [x] Done\r{kept_todos}- [x] Also done\r\n");
    let source = open_phase.replace(original_todos, &mixed_todos);
    let expected = open_phase.replace(original_todos, kept_todos);
    fs::write(&file, &source).expect("write mixed-ending plan");

    let checked = run(root, &["check"]);
    let diagnostic = stderr(&checked);
    assert!(checked.status.success(), "{diagnostic}");
    apply_and_read_backup(root, &source, &["prune", "--todos"]);
    let actual = fs::read_to_string(&file).expect("read pruned plan");
    assert_eq!(actual, expected);
}

#[test]
fn todos_keep_the_last_checked_item_and_then_do_nothing() {
    let directory = tempfile::tempdir().expect("create test directory");
    let root = directory.path();
    let file = root.join("PLAN.md");
    let first_todo = "- [x] Let shoppers search products by name.\n";
    let source = REFERENCE.replace("- [x] `just test` passes.", "- [ ] `just test` passes.");
    let expected = source.replace(first_todo, "");
    assert_prune(&source, &source, true);

    fs::write(&file, &source).expect("write plan");
    apply_and_read_backup(root, &source, &["prune", "--todos"]);
    let actual = fs::read_to_string(&file).expect("read pruned plan");
    assert_eq!(actual, expected);
    assert!(actual.contains("- [x] Show matching products in the results."));
    let checked = run(root, &["check"]);
    let diagnostic = stderr(&checked);
    assert!(checked.status.success(), "{diagnostic}");

    let fresh = tempfile::tempdir().expect("create no-op test directory");
    let fresh_root = fresh.path();
    let pruned = fresh_root.join("PLAN.md");
    fs::write(&pruned, &expected).expect("write pruned plan");
    let noop = run(fresh_root, &["prune", "--todos"]);
    let noop_diagnostic = stderr(&noop);
    assert!(noop.status.success(), "{noop_diagnostic}");
    assert_eq!(stdout(&noop), "");
    assert_eq!(
        fs::read_to_string(&pruned).expect("read unchanged plan"),
        expected
    );
    assert!(!fresh_root.join(".plan").exists());
}

#[test]
fn backup_failure_leaves_the_plan_untouched() {
    let directory = tempfile::tempdir().expect("create test directory");
    let root = directory.path();
    let file = root.join("PLAN.md");
    let backups = root.join(".plan");
    fs::write(&file, REFERENCE).expect("write plan");
    fs::write(backups, "not a directory").expect("block backup directory");
    let output = run(root, &["prune"]);
    assert!(!output.status.success());
    let diagnostic = stderr(&output);
    assert!(
        diagnostic.contains("could not replace plan"),
        "{diagnostic}"
    );
    let unchanged = fs::read_to_string(&file).expect("read unchanged plan");
    assert_eq!(unchanged, REFERENCE);
}

use std::{env, fmt::Write as _, fs, process};

use crate::utils::binary::{stderr, stdout};

const PLAN: &str = "---\nmode: interactive\n---\n\n# PLAN\n\
## Phase 1: Build\n\n\
### Todolist\n\n\
- [ ] Compile.\n\n\
### Acceptance Criteria\n\n\
- [x] Run the tests.\n\
- [ ] Stage the phase changes for review.\n- [ ] Obtain user approval.\n\
- [ ] Commit the changes after review approval.\n\n\
## Blocker\n\n\
```markdown\n\
## Phase 99: Example only\n\
---\n\
```\n";

fn check(directory: &std::path::Path) -> process::Output {
    process::Command::new(env!("CARGO_BIN_EXE_plan"))
        .current_dir(directory)
        .arg("check")
        .output()
        .expect("run plan check")
}

#[test]
fn json_report_and_schema_work_without_a_plan() {
    let directory = env::temp_dir().join(format!("plan-json-check-{}", process::id()));
    fs::create_dir_all(&directory).expect("create fixture directory");
    let run = |argument: &str| {
        process::Command::new(env!("CARGO_BIN_EXE_plan"))
            .current_dir(&directory)
            .args(["check", argument])
            .output()
            .expect("run plan check")
    };
    let schema = run("--json-schema");
    assert!(schema.status.success());
    let schema_json: serde_json::Value =
        serde_json::from_slice(&schema.stdout).expect("parse schema");
    assert_eq!(schema_json.get("type"), Some(&serde_json::json!("object")));
    let version: u8 = 3;
    assert_eq!(
        schema_json.pointer("/properties/schema_version/const"),
        Some(&serde_json::json!(version))
    );
    assert_eq!(
        schema_json.pointer("/$defs/generic/properties/code/not/const"),
        Some(&serde_json::json!("missing_required_criteria"))
    );
    assert_eq!(
        schema_json.pointer("/$defs/missing/additionalProperties"),
        Some(&serde_json::json!(false))
    );
    assert_eq!(
        schema_json.pointer("/$defs/missing/required"),
        Some(&serde_json::json!(["code", "missing", "locations"]))
    );
    let min_length: u8 = 1;
    assert_eq!(
        schema_json.pointer("/$defs/missing/properties/missing/items"),
        Some(&serde_json::json!({"type": "string", "minLength": min_length}))
    );
    let missing = run("--json");
    let failure: i32 = 2;
    assert_eq!(missing.status.code(), Some(failure));
    assert_eq!(stderr(&missing), "");
    let missing_json: serde_json::Value =
        serde_json::from_slice(&missing.stdout).expect("parse report");
    assert_eq!(
        missing_json.get("file"),
        Some(&serde_json::json!("PLAN.md"))
    );
    let diagnostic = missing_json.pointer("/diagnostics/0").expect("diagnostic");
    assert_eq!(
        diagnostic.get("code"),
        Some(&serde_json::json!("read_error"))
    );
    assert_eq!(diagnostic.get("line"), Some(&serde_json::Value::Null));
    let file = directory.join("PLAN.md");
    fs::write(file, PLAN).expect("write fixture");
    let valid = run("--json");
    assert!(valid.status.success());
    let valid_json: serde_json::Value =
        serde_json::from_slice(&valid.stdout).expect("parse report");
    assert_eq!(valid_json.get("diagnostics"), Some(&serde_json::json!([])));
    fs::remove_dir_all(directory).expect("remove fixture directory");
}

#[test]
fn requires_exact_criteria_in_each_phase_and_rejects_edits() {
    let directory = tempfile::tempdir().expect("directory");
    let root = directory.path();
    let file = root.join("PLAN.md");
    let source = PLAN.replace(
        "- [ ] Stage the phase changes for review.",
        "- [x] Stage the phase changes for review!",
    );
    fs::write(&file, &source).expect("write plan");
    let output = process::Command::new(env!("CARGO_BIN_EXE_plan"))
        .current_dir(root)
        .args(["check", "--json"])
        .output()
        .expect("run check");
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).expect("report");
    let diagnostics = report
        .get("diagnostics")
        .and_then(serde_json::Value::as_array)
        .expect("diagnostics");
    assert_eq!(diagnostics.len(), 1);
    let diagnostic = diagnostics.first().expect("diagnostic");
    assert_eq!(
        diagnostic.get("code"),
        Some(&serde_json::json!("missing_required_criteria"))
    );
    assert_eq!(
        diagnostic.get("missing"),
        Some(&serde_json::json!(["Stage the phase changes for review."]))
    );
    let edit = process::Command::new(env!("CARGO_BIN_EXE_plan"))
        .current_dir(root)
        .args(["insert", "1", "New"])
        .output()
        .expect("run insert");
    assert!(!edit.status.success());
    assert_eq!(fs::read_to_string(file).expect("read plan"), source);
}

#[test]
fn groups_exact_missing_sets_at_acceptance_headings() {
    let directory = tempfile::tempdir().expect("directory");
    let mut source = String::from("---\nmode: interactive\n---\n\n# PLAN\n\n");
    let fixtures: [(usize, &str); 4] = [
        (1, ""),
        (2, "- [ ] Commit the changes after review approval.\n"),
        (3, ""),
        (4, "- [ ] Stage the phase changes for review.\n"),
    ];
    for (number, extra) in fixtures {
        write!(source, "## Phase {number}: Work\n\n### Todolist\n\n- [ ] Work.\n\n### Acceptance Criteria\n\n- [ ] Verify.\n- [ ] Obtain user approval.\n{extra}\n").expect("write source");
    }
    source.push_str("## Blocker\n");
    let path = directory.path();
    let file = path.join("PLAN.md");
    fs::write(file, &source).expect("write plan");
    let binary = env!("CARGO_BIN_EXE_plan");
    let output = process::Command::new(binary)
        .current_dir(path)
        .args(["check", "--json"])
        .output()
        .expect("check");
    let failure: i32 = 1;
    let version: u8 = 3;
    assert_eq!(output.status.code(), Some(failure));
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).expect("report");
    assert_eq!(
        report.get("schema_version"),
        Some(&serde_json::json!(version))
    );
    let headings: Vec<_> = source
        .lines()
        .enumerate()
        .filter_map(|(index, line)| (line == "### Acceptance Criteria").then_some(index + 1))
        .collect();
    let first = headings.first().expect("first heading");
    let second = headings.get(1).expect("second heading");
    let third = headings.get(2).expect("third heading");
    let fourth = headings.get(3).expect("fourth heading");
    let [phase1, phase2, phase3, phase4]: [usize; 4] = [1, 2, 3, 4];
    let expected = serde_json::json!([
        {"code":"missing_required_criteria", "missing":["Stage the phase changes for review.", "Commit the changes after review approval."], "locations":[{"phase":phase1,"line":first}, {"phase":phase3,"line":third}]},
        {"code":"missing_required_criteria", "missing":["Stage the phase changes for review."], "locations":[{"phase":phase2,"line":second}]},
        {"code":"missing_required_criteria", "missing":["Commit the changes after review approval."], "locations":[{"phase":phase4,"line":fourth}]}
    ]);
    assert_eq!(report.get("diagnostics"), Some(&expected));
    let text = check(path);
    assert_eq!(text.status.code(), Some(failure));
    let text = stderr(&text);
    assert!(text.contains("Phases 1, 3"));
    assert!(text.contains("Phase 2"));
    assert!(text.contains("Phase 4"));
    assert_eq!(
        text.matches("- [ ] Stage the phase changes for review.")
            .count(),
        2
    );
    assert_eq!(
        text.matches("- [ ] Commit the changes after review approval.")
            .count(),
        2
    );
}

#[test]
fn review_criteria_are_required_for_unfinished_phases() {
    let directory = tempfile::tempdir().expect("directory");
    let root = directory.path();
    let file = root.join("PLAN.md");
    for (todo, criterion) in [(" ", "x"), ("x", " ")] {
        let source = format!(
            "---\nmode: interactive\n---\n\n# PLAN\n\n## Phase 1: Work\n\n### Todolist\n\n- [{todo}] Done.\n\n### Acceptance Criteria\n\n- [{criterion}] Verified.\n\n## Blocker\n"
        );
        fs::write(&file, source).expect("write plan");
        assert!(!check(root).status.success());
        let output = process::Command::new(env!("CARGO_BIN_EXE_plan"))
            .current_dir(root)
            .args(["check", "--json"])
            .output()
            .expect("run check");
        assert!(!output.status.success());
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).expect("report");
        let diagnostics = report
            .get("diagnostics")
            .and_then(serde_json::Value::as_array)
            .expect("diagnostics");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(
            diagnostics
                .first()
                .and_then(|diagnostic| diagnostic.get("code")),
            Some(&serde_json::json!("missing_required_criteria"))
        );
    }
}

#[test]
fn reports_independent_errors_across_phases() {
    let directory = env::temp_dir().join(format!("plan-recovery-{}", process::id()));
    fs::create_dir_all(&directory).expect("create fixture directory");
    let file = directory.join("PLAN.md");
    let source = "---\nmode: interactive\n---\n\n# PLAN\n\n## Phase 9: Bad number\n\n### Todolist\n\n- invalid one\n- invalid two\n\n### Acceptance Criteria\n\n- invalid three\n\n## Phase 2: Next\n\n### Todolist\n\n- invalid four\n\n### Acceptance Criteria\n\n- [ ] Good\n\n## Blocker\n\n```markdown\n## Phase 99: Example\n```\n";
    fs::write(file, source).expect("write fixture");
    let output = process::Command::new(env!("CARGO_BIN_EXE_plan"))
        .current_dir(&directory)
        .args(["check", "--json"])
        .output()
        .expect("run plan check");
    let failure: i32 = 1;
    assert_eq!(output.status.code(), Some(failure));
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).expect("parse report");
    let lines = report
        .get("diagnostics")
        .and_then(serde_json::Value::as_array)
        .expect("diagnostics");
    let actual: Vec<_> = lines.iter().filter_map(|item| item.get("line")).collect();
    let group = lines
        .iter()
        .find(|item| item.get("code") == Some(&serde_json::json!("missing_required_criteria")))
        .expect("group");
    let first_phase: u64 = 9;
    let second_phase: u64 = 2;
    let first_line: u64 = 14;
    let second_line: u64 = 24;
    assert_eq!(
        group.get("locations"),
        Some(
            &serde_json::json!([{"phase": first_phase, "line": first_line}, {"phase": second_phase, "line": second_line}])
        )
    );
    let expected_lines: [u64; 5] = [7, 11, 12, 16, 22];
    let expected = serde_json::json!(expected_lines);
    let expected = expected.as_array().expect("expected lines");
    let expected: Vec<_> = expected.iter().collect();
    assert_eq!(actual, expected);
    fs::remove_dir_all(directory).expect("remove fixture directory");
}

#[test]
fn reports_invalid_items_under_bare_phase_heading() {
    let directory = tempfile::tempdir().expect("create fixture directory");
    let source = "---\nmode: interactive\n---\n\n# PLAN\n\n## Phase\n\n### Todolist\n\n- invalid one\n- invalid two\n\n### Acceptance Criteria\n\n- invalid three\n\n## Phase 2: Next\n\n### Todolist\n\n- invalid four\n\n### Acceptance Criteria\n\n- [ ] Good\n\n## Blocker\n";
    let path = directory.path();
    let file = path.join("PLAN.md");
    fs::write(file, source).expect("write fixture");
    let output = process::Command::new(env!("CARGO_BIN_EXE_plan"))
        .current_dir(path)
        .args(["check", "--json"])
        .output()
        .expect("run plan check");
    let failure: i32 = 1;
    assert_eq!(output.status.code(), Some(failure));
    assert_eq!(stderr(&output), "");
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).expect("parse report");
    let diagnostics = report
        .get("diagnostics")
        .and_then(serde_json::Value::as_array)
        .expect("diagnostics");
    let actual: Vec<_> = diagnostics
        .iter()
        .filter(|item| item.get("line").is_some())
        .map(|item| {
            let line = item
                .get("line")
                .and_then(serde_json::Value::as_u64)
                .expect("line");
            let code = item
                .get("code")
                .and_then(serde_json::Value::as_str)
                .expect("code");
            (line, code)
        })
        .collect();
    assert_eq!(
        actual,
        [
            (7, "invalid_phase_heading"),
            (11, "invalid_checklist_item"),
            (12, "invalid_checklist_item"),
            (16, "invalid_checklist_item"),
            (18, "missing_required_criterion"),
            (18, "missing_required_criterion"),
            (18, "missing_required_criterion"),
            (22, "invalid_checklist_item"),
        ]
    );
}

#[test]
fn reports_missing_sections_and_headings_after_blocker() {
    let directory = tempfile::tempdir().expect("create fixture directory");
    let source = "---\nmode: interactive\n---\n\n# Plan\n\n## Phase 7: First\n\n### Todolist\n\n- not a task\n\n\
## Phase 2: Second\n\n### Todolist\n\n- [ ] Good\n\n### Acceptance Criteria\n\n- [ ] Good\n\n\
## Blocker\n\n## Unexpected\n\n# Also unexpected\n\n```markdown\n## Phase 99: Example\n```\n";
    let path = directory.path();
    let file = path.join("PLAN.md");
    fs::write(file, source).expect("write fixture");
    let output = process::Command::new(env!("CARGO_BIN_EXE_plan"))
        .current_dir(path)
        .args(["check", "--json"])
        .output()
        .expect("run plan check");
    let failure: i32 = 1;
    assert_eq!(output.status.code(), Some(failure));
    assert_eq!(stderr(&output), "");
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).expect("parse report");
    let diagnostics = report
        .get("diagnostics")
        .and_then(serde_json::Value::as_array)
        .expect("diagnostics");
    let actual: Vec<_> = diagnostics
        .iter()
        .filter(|item| item.get("line").is_some())
        .map(|item| {
            let line = item
                .get("line")
                .and_then(serde_json::Value::as_u64)
                .expect("line");
            let code = item
                .get("code")
                .and_then(serde_json::Value::as_str)
                .expect("code");
            (line, code)
        })
        .collect();
    assert_eq!(
        actual,
        [
            (5, "invalid_plan_heading"),
            (7, "invalid_phase_heading"),
            (11, "invalid_checklist_item"),
            (13, "missing_acceptance_criteria"),
            (25, "section_after_blocker"),
            (27, "section_after_blocker"),
        ]
    );
}

#[test]
fn checks_valid_and_invalid_plans_without_writing() {
    let temp = env::temp_dir();
    let pid = process::id();
    let name = format!("plan-check-{pid}");
    let directory = temp.join(name);
    fs::create_dir_all(&directory).expect("create fixture directory");
    let file = directory.join("PLAN.md");
    let reference = include_str!("../../PLAN.example.md");
    for source in [
        PLAN.to_string(),
        PLAN.replace('\n', "\r\n"),
        PLAN.replace(
            "```markdown",
            "<!-- blocker comment -->\n\nBlocker note.\n\n```markdown",
        ),
        reference.to_string(),
    ] {
        fs::write(&file, &source).expect("write fixture");
        let output = check(&directory);
        let diagnostic = stderr(&output);
        assert!(output.status.success(), "{diagnostic}");
        assert_eq!(stdout(&output), "");
        let unchanged = fs::read_to_string(&file).expect("read fixture");
        assert_eq!(unchanged, source);
    }
    let cases = [
        (
            "---\nmode: interactive\n---\n\n# Plan",
            "5: expected `# PLAN`",
        ),
        (
            "---\nmode: interactive\n---\n\n# PLAN   ",
            "5: expected `# PLAN`",
        ),
        (
            "---\niteration: 1\nmax_iterations: 2\n---\n\n# PLAN\n\n## Blocker\n",
            "1: expected front matter",
        ),
        (
            "---\nmode: interactive\n---\n\n# PLAN\n\nIntro\n",
            "7: expected `## Phase 1:",
        ),
        (
            "---\nmode: interactive\n---\n\n# PLAN\n\n## Specs\n",
            "7: expected `## Phase 1:",
        ),
        (
            "---\nmode: interactive\n---\n\n# PLAN\n\n## Phase 2: Build\n\n### Todolist\n\n- [ ] Compile.\n\n### Acceptance Criteria\n\n- [ ] Test.\n\n## Blocker\n",
            "7: expected `## Phase 1:",
        ),
        (
            "---\nmode: interactive\n---\n\n# PLAN\n\n## Phase 1: Build\n\n### Todolist\n\n- [ ] Compile.\n\n### Acceptance Criteria\n\n## Blocker\n",
            "15: expected a checklist",
        ),
        (
            "---\nmode: interactive\n---\n\n# PLAN\n\n## Phase 1: Build\n\nDescription\n\n### Todolist\n\n- [ ] Compile.\n\n### Acceptance Criteria\n\n- [ ] Test.\n\n## Blocker\n",
            "9: expected `### Todolist`",
        ),
        (
            "---\nmode: interactive\n---\n\n# PLAN\n\n## Phase 1: Build\n\n### Todolist\n\n- [ ] Compile.\n\n### Acceptance Criteria\n\n- [ ] Test.\n- [ ] Stage the phase changes for review.\n- [ ] Obtain user approval.\n- [ ] Commit the changes after review approval.\n\n---\n\n## Blocker\n",
            "20: expected `## Phase 2:",
        ),
        (
            "---\nmode: interactive\n---\n\n# PLAN\n\n<!-- extra -->\n\n## Blocker\n",
            "7: expected `## Phase 1:",
        ),
        (
            "---\nmode: interactive\n---\n\n# PLAN\n\nExtra text\n\n## Blocker\n",
            "7: expected `## Phase 1:",
        ),
        (
            "---\nmode: interactive\n---\n\n# PLAN\n\n## Phase 1: Build\n\n### Todolist\n\n- [ ] Compile.\n\n### Acceptance Criteria\n\n- [ ] Test.\n- [ ] Stage the phase changes for review.\n- [ ] Obtain user approval.\n- [ ] Commit the changes after review approval.\n\n<!-- outside blocker -->\n\n## Blocker\n",
            "20: expected `## Phase 2:",
        ),
    ];
    for (source, expected) in cases {
        fs::write(&file, source).expect("write invalid fixture");
        let output = check(&directory);
        let code: i32 = 1;
        assert_eq!(output.status.code(), Some(code));
        let diagnostic = stderr(&output);
        let expected = format!("PLAN.md:{expected}");
        assert!(diagnostic.starts_with(&expected), "{diagnostic}");
        let unchanged = fs::read_to_string(&file).expect("read invalid fixture");
        assert_eq!(unchanged, source);
    }
    fs::remove_file(file).expect("remove test file");
    let output = check(&directory);
    let diagnostic = stderr(&output);
    assert!(!output.status.success());
    assert!(
        diagnostic.contains("PLAN.md: could not read plan"),
        "{diagnostic}"
    );
    fs::remove_dir(directory).expect("remove fixture directory");
}

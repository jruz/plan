use std::{env, fs, process};

use crate::utils::binary::{stderr, stdout};

const PLAN: &str = "# PLAN\n\
## Phase 1: Build\n\n\
### Todolist\n\n\
- [ ] Compile.\n\n\
### Acceptance Criteria\n\n\
- [x] Run the tests.\n\n\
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
        ("# Plan", "1: expected `# PLAN`"),
        ("# PLAN   ", "1: expected `# PLAN`"),
        (
            "---\niteration: 1\nmax_iterations: 2\n---\n\n# PLAN\n\n## Blocker\n",
            "1: expected `# PLAN`",
        ),
        ("# PLAN\n\nIntro\n", "3: expected `## Phase 1:"),
        ("# PLAN\n\n## Specs\n", "3: expected `## Phase 1:"),
        (
            "# PLAN\n\n## Phase 2: Build\n\n### Todolist\n\n- [ ] Compile.\n\n### Acceptance Criteria\n\n- [ ] Test.\n\n## Blocker\n",
            "3: expected `## Phase 1:",
        ),
        (
            "# PLAN\n\n## Phase 1: Build\n\n### Todolist\n\n- [ ] Compile.\n\n### Acceptance Criteria\n\n## Blocker\n",
            "11: expected a checklist",
        ),
        (
            "# PLAN\n\n## Phase 1: Build\n\nDescription\n\n### Todolist\n\n- [ ] Compile.\n\n### Acceptance Criteria\n\n- [ ] Test.\n\n## Blocker\n",
            "5: expected `### Todolist`",
        ),
        (
            "# PLAN\n\n## Phase 1: Build\n\n### Todolist\n\n- [ ] Compile.\n\n### Acceptance Criteria\n\n- [ ] Test.\n\n---\n\n## Blocker\n",
            "13: expected `## Phase 2:",
        ),
        (
            "# PLAN\n\n<!-- extra -->\n\n## Blocker\n",
            "3: expected `## Phase 1:",
        ),
        (
            "# PLAN\n\nExtra text\n\n## Blocker\n",
            "3: expected `## Phase 1:",
        ),
        (
            "# PLAN\n\n## Phase 1: Build\n\n### Todolist\n\n- [ ] Compile.\n\n### Acceptance Criteria\n\n- [ ] Test.\n\n<!-- outside blocker -->\n\n## Blocker\n",
            "13: expected `## Phase 2:",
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

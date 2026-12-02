use std::{fs, process};

#[test]
fn generated_example_is_fresh_and_valid() {
    let directory = tempfile::tempdir().expect("directory");
    let binary = env!("CARGO_BIN_EXE_plan");
    let root = directory.path();
    let output = process::Command::new(binary)
        .current_dir(root)
        .arg("example")
        .output()
        .expect("run example");
    assert!(output.status.success());
    assert_eq!(
        output.stdout,
        include_bytes!("../../PLAN.example.md"),
        "Run `just example-generate` to update PLAN.example.md"
    );
    let file = root.join("PLAN.md");
    fs::write(file, &output.stdout).expect("write plan");
    let checked = process::Command::new(binary)
        .current_dir(root)
        .arg("check")
        .output()
        .expect("run check");
    assert!(checked.status.success());
}

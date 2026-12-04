use std::{fs, process::Command};

#[test]
fn review_missing_pdf_is_a_cli_failure() {
    let root = std::env::temp_dir().join(format!("grimoire-pdf-cli-{}", std::process::id()));
    fs::create_dir_all(root.join("manuscript")).unwrap();
    fs::write(root.join("manuscript/01-Scene.md"), "a complete sentence").unwrap();
    // A broken converter isolates this check from any installed office program.
    fs::write(root.join("soffice"), "").unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_grimoire"))
        .args(["export", "--pdf"])
        .arg(&root)
        .env("PATH", &root)
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("PDF"));
    assert!(
        fs::read_dir(root.join("exports"))
            .unwrap()
            .flatten()
            .any(|e| e.path().extension().is_some_and(|x| x == "docx"))
    );
    fs::remove_dir_all(root).unwrap();
}

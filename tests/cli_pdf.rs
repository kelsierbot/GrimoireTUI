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

/// An editor writes comments in the PDF, and the next export makes a new
/// one: the comments are still there, under a name of their own.
#[cfg(unix)]
#[test]
fn a_pdf_with_comments_in_it_stays_beside_the_new_one() {
    use std::os::unix::fs::PermissionsExt;
    let root = std::env::temp_dir().join(format!("grimoire-pdf-kept-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("manuscript")).unwrap();
    fs::write(root.join("manuscript/01-Scene.md"), "a complete sentence").unwrap();
    // Stands in for LibreOffice: a file of the right name in the right place.
    let office = root.join("soffice");
    let script = concat!(
        "#!/bin/sh\n",
        "while [ $# -gt 1 ]; do [ \"$1\" = --outdir ] && out=$2; shift; done\n",
        "name=${1##*/}\n",
        "echo \"the pages of $name\" > \"$out/${name%.*}.pdf\"\n",
    );
    fs::write(&office, script).unwrap();
    fs::set_permissions(&office, fs::Permissions::from_mode(0o755)).unwrap();
    let export = || {
        let result = Command::new(env!("CARGO_BIN_EXE_grimoire"))
            .args(["export", "--pdf", "--paperback"])
            .arg(&root)
            .env("PATH", &root)
            .output()
            .unwrap();
        assert!(result.status.success(), "{result:?}");
        String::from_utf8_lossy(&result.stdout).to_string()
    };
    let pdfs = || -> Vec<(String, String)> {
        let mut all: Vec<_> = fs::read_dir(root.join("exports"))
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|f| f.extension().is_some_and(|x| x == "pdf"))
            .map(|f| {
                let name = f.file_name().unwrap().to_string_lossy().to_string();
                (name, fs::read_to_string(&f).unwrap())
            })
            .collect();
        all.sort();
        all
    };
    export();
    let first = pdfs();
    assert_eq!(first.len(), 2, "{first:?}");
    assert!(!export().contains("it's kept"));
    assert_eq!(pdfs(), first, "made new in their place");
    for (name, _) in &first {
        fs::write(root.join("exports").join(name), "Cut the lamp.").unwrap();
    }
    let said = export();
    let now = pdfs();
    assert_eq!(said.matches("it's kept").count(), 2, "{said}");
    assert_eq!(now.len(), 4, "{now:?}");
    assert_eq!(now.iter().filter(|f| f.1 == "Cut the lamp.").count(), 2);
    assert!(first.iter().all(|f| now.contains(f)));
    export();
    assert_eq!(pdfs(), now);
    fs::remove_dir_all(root).unwrap();
}

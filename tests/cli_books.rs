#[cfg(unix)]
#[test]
fn suggested_commands_pass_one_absolute_path_to_the_shell() {
    use std::{fs, process::Command};
    let home = std::env::temp_dir().join(format!("grimoire-cli-books-{}", std::process::id()));
    fs::create_dir_all(&home).unwrap();
    fs::write(home.join("The Long Night.md"), "# One\nHello.\n").unwrap();
    let cli = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_grimoire"))
            .args(args)
            .current_dir(&home)
            .env("HOME", &home)
            .output()
            .unwrap()
    };
    for args in [
        &["new", "The Writer's $Book"][..],
        &["copy", "The Writer's $Book"],
        &["import", "The Long Night.md"],
    ] {
        let result = cli(args);
        assert!(result.status.success(), "{:?}", result.stderr);
        let output = String::from_utf8(result.stdout).unwrap();
        let command = output
            .lines()
            .last()
            .unwrap()
            .split_once("  grimoire ")
            .unwrap()
            .1;
        let checked = Command::new("sh")
            .args([
                "-c",
                &format!("set -- {command}\ntest \"$#\" = 1 && test -e \"$1\" && printf %s \"$1\""),
            ])
            .current_dir("/")
            .output()
            .unwrap();
        assert!(checked.status.success(), "{command}");
        if args[0] == "import" {
            assert!(
                std::path::Path::new(std::str::from_utf8(&checked.stdout).unwrap())
                    .starts_with(home.join("Documents/Grimoire Books"))
            );
        }
    }
    for args in [
        &["new", "one", "extra"][..],
        &["copy", "one", "extra"],
        &["import", "The Long Night.md", "one", "extra"],
        &["one", "extra"],
    ] {
        assert!(!cli(args).status.success());
    }
    fs::remove_dir_all(home).unwrap();
}

/// `grimoire export | head -1`: nobody reads the rest of what it says, and
/// the files are all made just the same.
#[test]
fn a_command_finishes_when_nobody_reads_what_it_says() {
    use std::process::{Command, Stdio};
    let home = std::env::temp_dir().join(format!("grimoire-cli-unread-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let book = home.join("book");
    std::fs::create_dir_all(book.join("manuscript")).unwrap();
    std::fs::write(book.join("manuscript/01-Scene.md"), "She took the lamp.").unwrap();
    let export = ["export", "--epub", "--docx", "--markdown"];
    for errors_too in [false, true] {
        for args in [
            &["--help"][..],
            &["where"],
            &["compile"],
            &["index"],
            &export,
        ] {
            let mut child = Command::new(env!("CARGO_BIN_EXE_grimoire"))
                .args(args)
                .current_dir(&book)
                .env("HOME", &home)
                .env("USERPROFILE", &home)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap();
            drop(child.stdout.take());
            if errors_too {
                drop(child.stderr.take());
            }
            let end = child.wait_with_output().unwrap();
            let said = String::from_utf8_lossy(&end.stderr);
            assert!(end.status.success(), "{args:?} {}: {said}", end.status);
            assert!(!said.contains("panicked"), "{args:?}: {said}");
        }
        let made = std::fs::read_dir(book.join("exports")).unwrap().count();
        assert_eq!(made, 3, "a Word file, an ebook and a Markdown file");
        std::fs::remove_dir_all(book.join("exports")).unwrap();
    }
    std::fs::remove_dir_all(home).unwrap();
}

/// A name from a very old disk isn't text to this system: said, and no crash.
#[cfg(target_os = "linux")]
#[test]
fn a_name_that_cant_be_read_is_told() {
    use std::os::unix::ffi::OsStrExt;
    for args in [&[&b"import"[..], b"Caf\xe9.md"][..], &[b"Caf\xe9"]] {
        let result = std::process::Command::new(env!("CARGO_BIN_EXE_grimoire"))
            .args(args.iter().map(|a| std::ffi::OsStr::from_bytes(a)))
            .env("HOME", std::env::temp_dir())
            .stdin(std::process::Stdio::null())
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&result.stderr);
        assert!(!result.status.success());
        assert!(said.contains("can't be read: Caf"), "{said}");
        assert!(!said.contains("panicked"), "{said}");
    }
}

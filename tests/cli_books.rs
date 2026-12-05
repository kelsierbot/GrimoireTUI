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

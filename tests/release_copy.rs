#[test]
fn readme_status_matches_package_release() {
    let mut lines = include_str!("../README.md").lines();
    assert!(lines.any(|line| line == "## Status"));
    let status = lines
        .take_while(|line| !line.starts_with("## "))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(status.contains(env!("CARGO_PKG_VERSION")) && status.contains("CHANGELOG.md"));
}

/// The example is cut into scenes by hand: none of them may stop in the middle
/// of a sentence.
#[test]
fn every_scene_of_the_example_ends_with_a_complete_paragraph() {
    fn scenes(dir: &std::path::Path, found: &mut Vec<std::path::PathBuf>) {
        for path in std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()) {
            if path.is_dir() {
                scenes(&path, found);
            } else if path.extension().is_some_and(|e| e == "md") {
                found.push(path);
            }
        }
    }
    let mut found = Vec::new();
    let story = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("example/manuscript");
    scenes(&story, &mut found);
    found.sort();
    assert_eq!(found.len(), 41);
    for path in &found {
        let scene = std::fs::read_to_string(path).unwrap();
        let last = scene.trim_end().lines().last().unwrap();
        assert!(
            last.ends_with(['.', '!', '?', '”', '*', '%']) && !last.starts_with('#'),
            "{}: {last}",
            path.display()
        );
    }
    let opener = std::fs::read_to_string(&found[0]).unwrap();
    assert!(opener.trim_end().ends_with("she was to get out again."));
}

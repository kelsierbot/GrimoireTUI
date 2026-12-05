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

#[test]
fn sample_opener_ends_with_a_complete_paragraph() {
    let scene = include_str!("../example/manuscript/01-page-one/01-chapter-one/01-the-archive.md")
        .replace("\r\n", "\n");
    let paragraph = scene.trim_end().rsplit("\n\n").next().unwrap();
    assert!(paragraph.ends_with('.') && paragraph.contains("the address"));
}

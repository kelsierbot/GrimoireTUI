#[test]
fn readme_status_matches_package_release() {
    let status = include_str!("../README.md")
        .split("## Status\n")
        .nth(1)
        .unwrap()
        .split("## ")
        .next()
        .unwrap();
    assert!(status.contains(env!("CARGO_PKG_VERSION")) && status.contains("CHANGELOG.md"));
}

#[test]
fn sample_opener_ends_with_a_complete_paragraph() {
    let scene = include_str!("../example/manuscript/01-page-one/01-chapter-one/01-the-archive.md");
    let paragraph = scene.trim_end().rsplit("\n\n").next().unwrap();
    assert!(paragraph.ends_with('.') && paragraph.contains("the address"));
}

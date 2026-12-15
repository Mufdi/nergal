use std::path::{Path, PathBuf};

const FORBIDDEN: &str = concat!("get_webview_window(", "\"main\")");

fn rust_sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_sources(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

fn is_test_file(path: &Path) -> bool {
    let name = path.file_name().unwrap().to_string_lossy();
    name.ends_with("_tests.rs") || name == "tests.rs" || name.starts_with("fake_")
}

fn hits(source: &str) -> Vec<usize> {
    source
        .lines()
        .enumerate()
        .filter(|(_, line)| line.contains(FORBIDDEN))
        .map(|(index, _)| index + 1)
        .collect()
}

#[test]
fn source_scan() {
    assert_eq!(hits(&format!("fn f() {{ app.{FORBIDDEN}; }}")), [1]);
    assert!(hits("fn f() { app.get_window(\"main\"); }").is_empty());
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    rust_sources(&root, &mut files);
    assert!(
        files.len() > 100,
        "the scan found only {} sources",
        files.len()
    );

    let mut offenders = Vec::new();
    for file in files.iter().filter(|file| !is_test_file(file)) {
        let source = std::fs::read_to_string(file).unwrap();
        for line in hits(&source) {
            let relative = file.strip_prefix(&root).unwrap();
            offenders.push(format!("{}:{line}", relative.display()));
        }
    }

    assert!(
        offenders.is_empty(),
        "a child webview in `main` makes this return None. Fix: use `get_window(\"main\")` or `get_webview(\"main\")`. Found at {offenders:?}"
    );
}

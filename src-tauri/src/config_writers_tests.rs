use std::path::Path;

/// Each exemption carries the reason it may touch the config file directly.
const EXEMPT: &[(&str, &str)] = &[
    ("config.rs", "defines the locked write path"),
    ("atomic_write.rs", "the write primitive itself"),
    (
        "migrate_legacy.rs",
        "one-time rewrite of legacy names at startup, before the daemon, the UI or any other writer exists",
    ),
    (
        "ctl/fake_host.rs",
        "test-only support compiled under cfg(test)",
    ),
];

const WRITE_TOKENS: &[&str] = &["write", "File::create", "OpenOptions", "copy(", "rename("];

fn violations_in(source: &str) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    for (index, line) in source.lines().enumerate() {
        if line.trim_start().starts_with("#[cfg(test)]") {
            break;
        }
        let raw_write = line.contains("config.json")
            && !line.contains("opencode.ai")
            && WRITE_TOKENS.iter().any(|token| line.contains(token));
        if line.contains(".save()") || line.contains("Config::config_path(") || raw_write {
            found.push((index + 1, line.trim().to_string()));
        }
    }
    found
}

fn scanned_sources() -> Vec<(String, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    for entry in walkdir::WalkDir::new(&root)
        .into_iter()
        .filter_map(Result::ok)
    {
        let path = entry.path();
        if path.extension().is_none_or(|ext| ext != "rs") {
            continue;
        }
        let relative = path
            .strip_prefix(&root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        let file_name = path.file_name().unwrap().to_string_lossy();
        if file_name.ends_with("_tests.rs") || EXEMPT.iter().any(|(name, _)| *name == relative) {
            continue;
        }
        files.push((relative, std::fs::read_to_string(path).unwrap()));
    }
    files
}

#[test]
fn no_writer_bypasses_the_lock() {
    let mut report = Vec::new();
    for (file, source) in scanned_sources() {
        for (line, text) in violations_in(&source) {
            report.push(format!(
                "[error] raw config write at src/{file}:{line}: `{text}`. Fix: use Config::update / Config::patch_raw."
            ));
        }
    }

    assert!(report.is_empty(), "\n{}", report.join("\n"));
}

#[test]
fn the_scan_reads_enough_files_to_mean_something() {
    assert!(scanned_sources().len() > 100);
}

#[test]
fn the_scan_flags_a_save_call_and_a_raw_config_json_write() {
    let source = "fn a() {\n    config.save().ok();\n}\nfn b() {\n    std::fs::write(dir.join(\"config.json\"), body).ok();\n}\n";

    let lines: Vec<usize> = violations_in(source)
        .into_iter()
        .map(|(line, _)| line)
        .collect();

    assert_eq!(lines, vec![2, 5]);
}

#[test]
fn a_config_json_write_inside_a_cfg_test_block_passes_the_scan() {
    let source = "fn real() {}\n\n#[cfg(test)]\nmod tests {\n    fn fixture() {\n        std::fs::write(dir.join(\"config.json\"), body).unwrap();\n        cfg.save().unwrap();\n    }\n}\n";

    assert!(violations_in(source).is_empty());
}

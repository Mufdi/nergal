use std::cell::Cell;
use std::ops::Range;
use std::path::Path;

use serde_json::{Value, json};

use super::{TranscriptRequest, search};

fn write(root: &Path, contents: &[Value]) {
    let dir = root.join("-r-app");
    std::fs::create_dir_all(&dir).unwrap();
    let lines: String = contents
        .iter()
        .enumerate()
        .map(|(n, content)| {
            let line = json!({"type": "assistant", "uuid": format!("u-{n}"),
                              "timestamp": "2026-12-01T10:00:00.000Z", "cwd": "/r/app",
                              "message": {"content": content}});
            format!("{line}\n")
        })
        .collect();
    std::fs::write(dir.join("C1.jsonl"), lines).unwrap();
}

fn text(text: &str) -> Value {
    json!([{"type": "text", "text": text}])
}

fn fragments(found: &Value) -> Vec<String> {
    found["results"]
        .as_array()
        .expect("a results list")
        .iter()
        .map(|r| r["fragment"].as_str().unwrap_or_default().to_string())
        .collect()
}

#[test]
fn a_line_longer_than_8_mb_is_skipped() {
    let root = tempfile::tempdir().unwrap();
    let long = format!("deploy {}", "word ".repeat(1_800_000));
    write(root.path(), &[text(&long), text("deploy short")]);
    let request = TranscriptRequest::new(root.path().to_path_buf(), "deploy");

    let found = search(&request, &|| false, &|_: &str| Ok(Vec::new())).unwrap();

    assert_eq!(found["total"], json!(1));
    assert_eq!(fragments(&found), ["deploy short"]);
    assert_eq!(found["truncated"], json!(false));
}

#[test]
fn the_time_limit_ends_between_two_matches_of_one_message() {
    let root = tempfile::tempdir().unwrap();
    write(root.path(), &[text("deploy deploy")]);
    let request = TranscriptRequest::new(root.path().to_path_buf(), "deploy");
    let over = Cell::new(false);
    let everything = |message: &str| -> anyhow::Result<Vec<Range<usize>>> {
        over.set(true);
        Ok(std::iter::once(0..message.len()).collect())
    };

    let found = search(&request, &|| over.get(), &everything).unwrap();

    assert_eq!(fragments(&found), Vec::<String>::new());
    assert_eq!(found["truncated"], json!(true));
    assert_eq!(found["searched"], json!(0));
}

#[test]
fn the_time_limit_ends_between_two_messages_of_one_record() {
    let root = tempfile::tempdir().unwrap();
    let content = json!([
        {"type": "text", "text": "deploy one"},
        {"type": "tool_use", "id": "t1", "name": "Bash", "input": {"command": "deploy two"}},
    ]);
    write(root.path(), &[content]);
    let request = TranscriptRequest::new(root.path().to_path_buf(), "deploy");
    let over = Cell::new(false);

    let found = search(&request, &|| over.get(), &|_: &str| {
        over.set(true);
        Ok(Vec::new())
    })
    .unwrap();

    assert_eq!(fragments(&found), ["deploy one"]);
    assert_eq!(found["truncated"], json!(true));
}

#[test]
fn a_credential_on_either_side_withholds_a_match_among_many() {
    let root = tempfile::tempdir().unwrap();
    let message = format!("KEY {}deploy KEY {}KEY", "a ".repeat(200), "b ".repeat(200));
    write(root.path(), &[text(&message)]);
    let request = TranscriptRequest::new(root.path().to_path_buf(), "deploy");

    // Reported out of order, as no rule of the search may depend on the order of a detector.
    let found = search(&request, &|| false, &|masked: &str| {
        let mut ranges: Vec<Range<usize>> = masked
            .match_indices("KEY")
            .map(|(at, word)| at..at + word.len())
            .collect();
        ranges.reverse();
        Ok(ranges)
    })
    .unwrap();

    assert_eq!(found["results"][0]["withheld"], json!(true));
}

use std::cell::Cell;
use std::ops::Range;
use std::path::Path;
use std::time::{Duration, Instant, SystemTime};

use serde_json::{Value, json};

use super::{TranscriptRequest, answer, search};

const DAY: u64 = 86_400;

fn write(root: &Path, id: &str, text: &str, age_secs: u64) {
    let dir = root.join("-r-app");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("{id}.jsonl"));
    let line = json!({"type": "assistant", "uuid": id, "timestamp": "2026-12-01T10:00:00.000Z",
                      "cwd": "/r/app",
                      "message": {"content": [{"type": "text", "text": text}]}});
    std::fs::write(&path, format!("{line}\n")).unwrap();
    std::fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(SystemTime::now() - Duration::from_secs(age_secs))
        .unwrap();
}

fn finds_nothing(_: &str) -> anyhow::Result<Vec<Range<usize>>> {
    Ok(Vec::new())
}

fn fails(_: &str) -> anyhow::Result<Vec<Range<usize>>> {
    anyhow::bail!("no detector")
}

fn ids(transcripts: &Value) -> Vec<String> {
    transcripts["results"]
        .as_array()
        .expect("a results list")
        .iter()
        .map(|r| r["transcript_id"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn a_failing_detector_withholds_the_fragment() {
    let root = tempfile::tempdir().unwrap();
    write(root.path(), "C1", "deploy now", 60);
    let run = |text: &str| {
        let request = TranscriptRequest::new(root.path().to_path_buf(), text);
        search(&request, &|| false, &fails).unwrap()
    };

    let whole = run("deploy");
    let part = run("depl");

    assert_eq!(ids(&whole), ["C1"]);
    assert_eq!(whole["results"][0]["fragment"], Value::Null);
    assert_eq!(whole["results"][0]["withheld"], json!(true));
    assert_eq!(ids(&part), Vec::<String>::new());
    assert_eq!(part["total"], json!(0));
}

#[test]
fn a_search_that_runs_out_of_time_returns_the_newest_part() {
    let root = tempfile::tempdir().unwrap();
    write(root.path(), "C1", "deploy", DAY);
    write(root.path(), "C2", "deploy", 60);
    let out_of_time = Cell::new(false);
    let request = TranscriptRequest::new(root.path().to_path_buf(), "deploy");

    // The limit ends as soon as the first matching message has been read.
    let found = search(&request, &|| out_of_time.get(), &|_: &str| {
        out_of_time.set(true);
        Ok(Vec::new())
    })
    .unwrap();

    assert_eq!(ids(&found), ["C2"]);
    assert_eq!(found["truncated"], json!(true));
    assert_eq!(found["searched"], json!(1));
    assert_eq!(found["eligible"], json!(2));
}

#[test]
fn earlier_work_shortens_the_transcript_search() {
    let root = tempfile::tempdir().unwrap();
    write(root.path(), "C1", "deploy", 60);
    let request = TranscriptRequest::new(root.path().to_path_buf(), "deploy");
    let hit = json!([{"path": "notes.md"}]);
    let started = Instant::now()
        .checked_sub(Duration::from_secs(45))
        .expect("a clock older than the limit");

    let late = answer(hit.clone(), &request, started, &finds_nothing).unwrap();
    let in_time = answer(hit.clone(), &request, Instant::now(), &finds_nothing).unwrap();

    assert_eq!(late["hits"], hit);
    assert_eq!(ids(&late["transcripts"]), Vec::<String>::new());
    assert_eq!(late["transcripts"]["searched"], json!(0));
    assert_eq!(late["transcripts"]["truncated"], json!(true));
    assert_eq!(ids(&in_time["transcripts"]), ["C1"]);
    assert_eq!(in_time["transcripts"]["truncated"], json!(false));
}

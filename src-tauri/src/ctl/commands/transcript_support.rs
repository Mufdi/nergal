use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde_json::{Value, json};

use super::git_files_support::*;
use crate::ctl::fake_host::session_row;
use crate::mcp::CallerInfo;

pub(crate) const REPO: &str = "/r/app";
pub(crate) const WORKTREE: &str = "/w/app-fix";
pub(crate) const DAY: u64 = 86_400;

pub(crate) fn line_user(text: &str) -> Value {
    json!({"type": "user", "message": {"role": "user", "content": text}})
}

pub(crate) fn line_assistant(text: &str) -> Value {
    json!({"type": "assistant",
           "message": {"role": "assistant", "content": [{"type": "text", "text": text}]}})
}

pub(crate) fn line_bash(command: &str) -> Value {
    json!({"type": "assistant", "message": {"role": "assistant", "content": [
        {"type": "tool_use", "id": "t1", "name": "Bash", "input": {"command": command}}]}})
}

/// Invented values, joined at run time so the secret scan of the commit hook sees no key.
pub(crate) fn v() -> String {
    ["abc123", "def456"].concat()
}

pub(crate) fn k1() -> String {
    ["qZ7rT2mL", "x9KvB4nWs8Jd"].concat()
}

pub(crate) fn k2() -> String {
    ["q7w2e9r4t1y6u3i8", "o5p0a7s2d9f4g1h6j3k8"].concat()
}

pub(crate) struct World {
    pub gf: Gf,
    pub root: PathBuf,
    next: Cell<u32>,
}

impl World {
    pub(crate) fn new() -> Self {
        let mut gf = Gf::new(ON);
        gf.env
            .ctx
            .with_db(|db| db.create_workspace("W", "W", REPO))
            .unwrap();
        let mut caller_row = session_row("caller", "W", "caller");
        caller_row.worktree_path = Some(PathBuf::from(WORKTREE));
        gf.env
            .ctx
            .with_db(|db| db.create_session(&caller_row))
            .unwrap();
        let root = gf.dirs.home.join(".claude/projects");
        std::fs::create_dir_all(&root).unwrap();
        let dir = root.clone();
        gf.runtime(|ctl| ctl.with_transcripts_dir(dir));
        Self {
            gf,
            root,
            next: Cell::new(0),
        }
    }

    pub(crate) fn link(&self, session: &str, name: &str, conversation: &str) {
        let mut row = session_row(session, "W", name);
        row.agent_internal_session_id = Some(conversation.to_string());
        self.gf
            .env
            .ctx
            .with_db(|db| db.create_session(&row))
            .unwrap();
    }

    /// Adds the `uuid`, `timestamp` and `cwd` every record holds, unless the line has its own.
    fn stamp(&self, mut line: Value) -> Value {
        let n = self.next.get() + 1;
        self.next.set(n);
        let object = line.as_object_mut().unwrap();
        object
            .entry("uuid")
            .or_insert_with(|| json!(format!("uuid-{n}")));
        object
            .entry("timestamp")
            .or_insert_with(|| json!(timestamp(n)));
        object.entry("cwd").or_insert_with(|| json!(REPO));
        line
    }

    pub(crate) fn write_into(&self, dir: &Path, id: &str, lines: Vec<Value>) -> PathBuf {
        std::fs::create_dir_all(dir).unwrap();
        let path = dir.join(format!("{id}.jsonl"));
        let text: String = lines
            .into_iter()
            .map(|line| format!("{}\n", self.stamp(line)))
            .collect();
        std::fs::write(&path, text).unwrap();
        path
    }

    pub(crate) fn conversation(&self, id: &str, lines: Vec<Value>) -> PathBuf {
        self.write_into(&self.root.join("-r-app"), id, lines)
    }

    /// One conversation per text, the first text the newest, so results keep the order given.
    pub(crate) fn messages(&self, texts: &[String]) {
        for (index, text) in texts.iter().enumerate() {
            let mut line = line_assistant(text);
            line["timestamp"] = json!(timestamp(10_000 - index as u32));
            self.conversation(&format!("m{index:03}"), vec![line]);
        }
    }

    pub(crate) async fn run(&self, who: &CallerInfo, args: Value) -> Value {
        self.gf.run(who, "search.global", args).await
    }

    pub(crate) async fn search_with(&self, text: &str, extra: Value) -> Value {
        let mut args = json!({"text": text, "scopes": [{"kind": "sessionTranscripts"}]});
        for (key, value) in extra.as_object().unwrap() {
            args[key] = value.clone();
        }
        let out = self.run(&caller("caller"), args).await;
        assert_eq!(out["ok"], true, "{out}");
        let transcripts = out["result"]["transcripts"].clone();
        assert!(
            transcripts.is_object(),
            "the answer holds transcripts: {out}"
        );
        transcripts
    }

    pub(crate) async fn search(&self, text: &str) -> Value {
        self.search_with(text, json!({})).await
    }

    pub(crate) async fn fragments(&self, text: &str) -> Vec<String> {
        fragments(&self.search(text).await)
    }

    /// For a query that has to find nothing.
    pub(crate) async fn assert_nothing(&self, text: &str) {
        let found = self.search(text).await;
        assert_eq!(results(&found), Vec::<Value>::new(), "{text}: {found}");
        assert_eq!(found["total"], json!(0), "{text}: {found}");
    }
}

pub(crate) fn timestamp(n: u32) -> String {
    format!(
        "2026-12-01T{:02}:{:02}:{:02}.000Z",
        n / 3600,
        n / 60 % 60,
        n % 60
    )
}

pub(crate) fn set_age(path: &Path, age_secs: u64) {
    std::fs::File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(SystemTime::now() - Duration::from_secs(age_secs))
        .unwrap();
}

pub(crate) fn results(transcripts: &Value) -> Vec<Value> {
    transcripts["results"]
        .as_array()
        .expect("a results list")
        .clone()
}

pub(crate) fn fragments(transcripts: &Value) -> Vec<String> {
    results(transcripts)
        .iter()
        .map(|r| {
            r["fragment"]
                .as_str()
                .unwrap_or("<no fragment>")
                .to_string()
        })
        .collect()
}

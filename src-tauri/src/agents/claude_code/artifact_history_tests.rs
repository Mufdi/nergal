use super::artifacts_tests::{LINK, built_in, entry, server, user_turn, write_rows};
use crate::commands::artifacts::{
    ArtifactEntry, ArtifactList, conversation_source, index_conversation, list_session, read_core,
};
use crate::db::{Database, SharedDb};
use crate::hooks::events::HookEvent;
use crate::hooks::server::record_cc_conversation_id;
use crate::models::{Session, SessionStatus};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub(crate) struct World {
    pub tmp: tempfile::TempDir,
    pub db: SharedDb,
}

impl World {
    pub(crate) fn new() -> Self {
        let db = Database::open_in_memory().unwrap();
        db.create_workspace("ws1", "ws", "/repo").unwrap();
        Self::with(Arc::new(Mutex::new(db)))
    }

    pub(crate) fn with(db: SharedDb) -> Self {
        Self {
            tmp: tempfile::tempdir().unwrap(),
            db,
        }
    }

    pub(crate) fn session(&self, id: &str, agent_id: &str, conversation: &str) {
        self.db
            .lock()
            .unwrap()
            .create_session(&Session {
                id: id.into(),
                name: id.into(),
                workspace_id: "ws1".into(),
                worktree_path: None,
                worktree_branch: None,
                merge_target: None,
                status: SessionStatus::Idle,
                created_at: 0,
                updated_at: 0,
                agent_id: agent_id.into(),
                agent_internal_session_id: Some(conversation.into()),
                agent_capabilities: Vec::new(),
                worktree_pending_delete: false,
                pinned_note_paths: Vec::new(),
                launch_options: None,
                env_shells: Vec::new(),
                active_clickup_task_id: None,
                pinned_clickup_task_ids: Vec::new(),
                active_linear_issue_id: None,
                pinned_linear_issue_ids: Vec::new(),
            })
            .unwrap();
    }

    fn claude(conversation: &str) -> Self {
        let w = Self::new();
        w.session("s1", "claude-code", conversation);
        w
    }

    fn projects(&self) -> PathBuf {
        self.tmp.path().join("projects")
    }

    fn transcript_path(&self, conversation: &str) -> PathBuf {
        self.projects()
            .join("-repo")
            .join(format!("{conversation}.jsonl"))
    }

    fn subagent_path(&self, conversation: &str) -> PathBuf {
        self.projects()
            .join("-repo")
            .join(conversation)
            .join("subagents")
            .join("agent-invented.jsonl")
    }

    /// Writes a transcript that opens with a user turn, so it counts as a conversation.
    pub(crate) fn transcript(&self, conversation: &str, publishes: &[[Value; 2]]) {
        let mut rows = vec![user_turn()];
        rows.extend(publishes.concat());
        write_rows(&self.transcript_path(conversation), &rows);
    }

    fn continued(&self, from: &str, to: &str, publishes: &[[Value; 2]]) {
        let mut rows = vec![user_turn()];
        rows.extend(publishes.concat());
        rows.push(json!({"type": "continued-in", "sessionId": from, "continuedInSessionId": to}));
        write_rows(&self.transcript_path(from), &rows);
    }

    fn delete_transcript(&self, conversation: &str) {
        std::fs::remove_file(self.transcript_path(conversation)).unwrap();
    }

    fn page(&self, name: &str, body: &str) -> String {
        let path = self.tmp.path().join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, body).unwrap();
        path.to_str().unwrap().to_string()
    }

    /// Changes the stored conversation without the hook, as a session that was never recorded.
    fn store(&self, session: &str, conversation: &str) {
        self.db
            .lock()
            .unwrap()
            .update_agent_internal_session_id(session, conversation)
            .unwrap();
    }

    fn hook(&self, session: &str, event: HookEvent) {
        let ids = record_cc_conversation_id(&self.db.lock().unwrap(), session, &event);
        for id in ids {
            index_conversation(&self.db, session, &id, &[self.projects()]);
        }
    }

    fn starts(&self, session: &str, conversation: &str) {
        self.hook(
            session,
            HookEvent::SessionStart {
                session_id: conversation.into(),
            },
        );
    }

    fn ends(&self, session: &str, conversation: &str) {
        self.hook(
            session,
            HookEvent::SessionEnd {
                session_id: conversation.into(),
                reason: None,
            },
        );
    }

    fn try_list(&self, session: &str) -> Result<ArtifactList, String> {
        list_session(&self.db, session, &[self.projects()])
    }

    pub(crate) fn list(&self, session: &str) -> Vec<ArtifactEntry> {
        self.try_list(session).unwrap().entries
    }

    fn read(&self, artifact_id: &str) -> Result<String, String> {
        let source = conversation_source(&self.db.lock().unwrap(), "s1");
        read_core(source.as_ref(), &[self.projects()], artifact_id)
    }

    fn count(&self, table: &str, session: &str) -> i64 {
        let db = self.db.lock().unwrap();
        let exists: i64 = db
            .conn()
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
                [table],
                |r| r.get(0),
            )
            .unwrap();
        if exists == 0 {
            return 0;
        }
        db.conn()
            .query_row(
                &format!("SELECT COUNT(*) FROM {table} WHERE session_id = ?1"),
                [session],
                |r| r.get(0),
            )
            .unwrap()
    }

    pub(crate) fn publishes_stored(&self, session: &str) -> i64 {
        self.count("session_publishes", session)
    }

    pub(crate) fn rows_stored(&self, session: &str) -> i64 {
        self.count("session_conversations", session) + self.publishes_stored(session)
    }

    fn overwrite_stored(&self, column: &str, artifact_id: &str, value: &str) {
        let changed = self
            .db
            .lock()
            .unwrap()
            .conn()
            .execute(
                &format!("UPDATE session_publishes SET {column} = ?1 WHERE artifact_id = ?2"),
                [value, artifact_id],
            )
            .unwrap();
        assert_eq!(changed, 1);
    }
}

/// A publish by the built-in tool without a link or a readable page.
pub(crate) fn plain(at: &str, id: &str, title: &str) -> [Value; 2] {
    built_in(at, id, title, 1, None, "/nowhere/page.html")
}

fn summary(entries: &[ArtifactEntry]) -> Vec<(&str, bool)> {
    entries.iter().map(|e| (e.id.as_str(), e.earlier)).collect()
}

fn sorted(entries: &[ArtifactEntry]) -> Vec<(&str, bool)> {
    let mut all = summary(entries);
    all.sort_unstable();
    all
}

#[cfg(unix)]
fn set_mode(path: &std::path::Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}

#[test]
fn a_new_conversation_keeps_the_earlier_publishes() {
    let w = World::claude("c1");
    w.transcript("c1", &[plain("10:00", "a1", "Report")]);
    w.list("s1");
    w.transcript("c2", &[]);
    w.store("s1", "c2");

    let entries = w.list("s1");

    assert_eq!(summary(&entries), [("a1", true)]);
    assert_eq!(entries[0].title, "Report");
}

#[test]
fn a_deleted_transcript_keeps_its_remembered_publishes() {
    let w = World::claude("c1");
    w.transcript(
        "c1",
        &[built_in(
            "10:00",
            "a1",
            "Report",
            1,
            Some(LINK),
            "/nowhere/a.html",
        )],
    );
    w.list("s1");
    w.transcript("c2", &[]);
    w.store("s1", "c2");
    w.delete_transcript("c1");

    let entries = w.list("s1");

    assert_eq!(summary(&entries), [("a1", true)]);
    assert_eq!(entries[0].title, "Report");
    assert_eq!(entries[0].version, "v1");
    assert_eq!(entries[0].url.as_deref(), Some(LINK));
}

#[test]
fn a_later_publish_of_a_left_conversation_is_recorded() {
    let w = World::claude("c1");
    let a1 = plain("10:00", "a1", "One");
    w.continued("c1", "c1b", std::slice::from_ref(&a1));
    w.transcript("c1b", &[]);
    w.list("s1");
    w.transcript("c2", &[]);
    w.store("s1", "c2");

    write_rows(&w.subagent_path("c1"), &plain("10:10", "a2", "Two"));
    let a3 = plain("10:20", "a3", "Three");
    w.transcript("c1b", std::slice::from_ref(&a3));

    assert_eq!(
        sorted(&w.list("s1")),
        [("a1", true), ("a2", true), ("a3", true)]
    );

    w.delete_transcript("c1");
    w.transcript("c1b", &[a3, plain("10:30", "a4", "Four")]);

    assert_eq!(
        sorted(&w.list("s1")),
        [("a1", true), ("a2", true), ("a3", true), ("a4", true)]
    );
}

#[cfg(unix)]
#[test]
fn an_unreadable_subagent_transcript_is_read_again() {
    let w = World::claude("c1");
    w.transcript("c1", &[plain("10:00", "a1", "One")]);
    w.transcript("c2", &[]);
    write_rows(&w.subagent_path("c1"), &plain("10:10", "a2", "Two"));
    set_mode(&w.subagent_path("c1"), 0o000);
    w.starts("s1", "c2");

    assert_eq!(summary(&w.list("s1")), [("a1", true)]);

    set_mode(&w.subagent_path("c1"), 0o600);

    assert_eq!(sorted(&w.list("s1")), [("a1", true), ("a2", true)]);
}

#[test]
fn a_conversation_is_recorded_when_the_session_leaves_it() {
    let w = World::claude("c1");
    w.transcript("c1", &[plain("10:00", "a1", "One")]);
    w.transcript("c2", &[]);

    w.starts("s1", "c2");
    w.delete_transcript("c1");

    assert_eq!(summary(&w.list("s1")), [("a1", true)]);
}

#[test]
fn a_conversation_is_recorded_when_it_ends() {
    let w = World::claude("c1");
    w.transcript("c1", &[plain("10:00", "a1", "One")]);

    w.ends("s1", "c1");
    w.delete_transcript("c1");

    assert_eq!(summary(&w.list("s1")), [("a1", true)]);
}

#[test]
fn a_codex_session_records_nothing() {
    let w = World::new();
    w.session("x1", "codex", "t0");
    w.transcript("t1", &[plain("10:00", "a1", "One")]);

    w.starts("x1", "t1");
    w.ends("x1", "t1");
    let entries = w.list("x1");

    assert_eq!(summary(&entries), []);
    assert_eq!(w.rows_stored("x1"), 0);
}

#[test]
fn an_artifact_published_again_appears_once() {
    let w = World::claude("c1");
    w.transcript(
        "c1",
        &[built_in(
            "10:00",
            "a1",
            "Report",
            1,
            Some(LINK),
            "/nowhere/a.html",
        )],
    );
    w.list("s1");
    assert_eq!(w.publishes_stored("s1"), 1, "c1 was not remembered");
    w.transcript(
        "c2",
        &[built_in(
            "11:00",
            "a1",
            "Report final",
            2,
            Some(LINK),
            "/nowhere/a.html",
        )],
    );
    w.store("s1", "c2");

    let entries = w.list("s1");

    assert_eq!(summary(&entries), [("a1", false)]);
    assert_eq!(entries[0].title, "Report final");
    assert_eq!(entries[0].version, "v2");
}

#[test]
fn a_later_conversation_keeps_or_drops_the_page() {
    let w = World::claude("c1");
    let index = w.page("b2/index.html", "<p>b2</p>");
    let other = w.page("c3/index.html", "<p>c3</p>");
    let style = w.page("b2/style.css", "p{}");
    w.transcript(
        "c1",
        &[
            server(
                "10:00",
                "publish_files",
                "b2",
                "B",
                1,
                None,
                &[("index.html", &index)],
            ),
            server(
                "10:01",
                "publish_files",
                "c3",
                "C",
                1,
                None,
                &[("index.html", &other)],
            ),
        ],
    );
    w.list("s1");
    w.transcript(
        "c2",
        &[
            server(
                "11:00",
                "publish_files",
                "b2",
                "B",
                2,
                None,
                &[("style.css", &style)],
            ),
            server("11:01", "edit_version", "c3", "C", 2, None, &[]),
        ],
    );
    w.store("s1", "c2");

    let entries = w.list("s1");

    assert!(entry(&entries, "b2").has_page);
    assert!(!entry(&entries, "c3").has_page);
}

#[test]
fn a_resumed_conversation_does_not_bring_back_an_old_page() {
    let w = World::claude("c1");
    let index = w.page("a1/index.html", "<p>a1</p>");
    let style = w.page("a1/style.css", "p{}");
    let first = server(
        "10:00",
        "publish_files",
        "a1",
        "A",
        1,
        None,
        &[("index.html", &index)],
    );
    w.transcript("c1", std::slice::from_ref(&first));
    w.list("s1");
    w.transcript(
        "c2",
        &[server("11:00", "edit_version", "a1", "A", 2, None, &[])],
    );
    w.store("s1", "c2");
    w.list("s1");
    w.store("s1", "c1");
    let third = server(
        "12:00",
        "publish_files",
        "a1",
        "A",
        3,
        None,
        &[("style.css", &style)],
    );
    w.transcript("c1", &[first, third]);

    let once = w.list("s1");
    let twice = w.list("s1");

    assert_eq!(summary(&once), [("a1", false)]);
    assert!(!once[0].has_page);
    assert_eq!(summary(&twice), [("a1", false)]);
    assert!(!twice[0].has_page);
}

#[test]
fn one_artifact_under_two_identifiers_stays_one() {
    let w = World::claude("c1");
    w.transcript(
        "c1",
        &[
            built_in("10:00", "z9", "Old", 1, Some(LINK), "/nowhere/z.html"),
            built_in("10:30", "a1", "New", 2, Some(LINK), "/nowhere/a.html"),
        ],
    );
    w.list("s1");
    w.transcript("c2", &[plain("11:00", "z9", "Again")]);
    w.store("s1", "c2");
    w.delete_transcript("c1");

    let entries = w.list("s1");

    assert_eq!(entries.len(), 1, "{entries:?}");
    assert!(!entries[0].earlier);
    assert_eq!(entries[0].url.as_deref(), Some(LINK));
}

#[test]
fn a_resumed_conversation_returns_to_the_first_group() {
    let w = World::claude("c1");
    w.transcript("c1", &[plain("10:00", "a1", "One")]);
    w.list("s1");
    w.transcript("c2", &[plain("11:00", "b2", "Two")]);
    w.store("s1", "c2");
    w.list("s1");
    w.store("s1", "c1");

    assert_eq!(summary(&w.list("s1")), [("a1", false), ("b2", true)]);
}

#[test]
fn a_move_to_a_continuation_keeps_one_group() {
    let w = World::claude("c1");
    w.continued("c1", "c1b", &[plain("10:00", "a1", "One")]);
    w.transcript("c1b", &[]);
    w.list("s1");
    assert_eq!(w.publishes_stored("s1"), 1, "c1 was not remembered");
    w.store("s1", "c1b");
    w.transcript("c1b", &[plain("11:00", "a2", "Two")]);

    assert_eq!(summary(&w.list("s1")), [("a2", false), ("a1", false)]);
}

#[cfg(unix)]
#[test]
fn an_unreadable_earlier_transcript_keeps_its_entries() {
    let w = World::claude("c1");
    let a1 = plain("10:00", "a1", "One");
    w.transcript("c1", std::slice::from_ref(&a1));
    w.list("s1");
    w.transcript("c2", &[]);
    w.store("s1", "c2");
    w.transcript("c1", &[a1, plain("10:30", "a5", "Changed")]);
    set_mode(&w.transcript_path("c1"), 0o000);

    let list = w.try_list("s1").expect("an earlier transcript only warns");

    assert_eq!(summary(&list.entries), [("a1", true)]);
}

/// Records `publishes` under `c1`, then leaves it and removes its transcript.
fn remembered_only(w: &World, publishes: &[[Value; 2]]) {
    w.transcript("c1", publishes);
    w.list("s1");
    w.transcript("c2", &[]);
    w.store("s1", "c2");
    w.delete_transcript("c1");
}

#[test]
fn a_stored_foreign_link_is_not_offered() {
    let w = World::claude("c1");
    remembered_only(
        &w,
        &[built_in(
            "10:00",
            "a1",
            "One",
            1,
            Some(LINK),
            "/nowhere/a.html",
        )],
    );
    assert_eq!(summary(&w.list("s1")), [("a1", true)]);

    w.overwrite_stored("url", "a1", "https://claude.ai.evil.example/a");
    let entries = w.list("s1");

    assert_eq!(summary(&entries), [("a1", true)]);
    assert_eq!(entries[0].url, None);
}

#[test]
fn a_stored_page_path_follows_the_preview_rules() {
    let w = World::claude("c1");
    let ok = w.page("ok.html", "<p>twenty bytes..</p>");
    let manifest = w.page("canvas.json", "{}");
    let huge = w.page("huge.html", "");
    std::fs::File::options()
        .write(true)
        .open(&huge)
        .unwrap()
        .set_len(16_777_217)
        .unwrap();
    // "../index.html" exists from the test's working directory, so resolving it would show.
    let stored = [
        ("ok", ok.as_str()),
        ("json", manifest.as_str()),
        ("huge", huge.as_str()),
        ("relative", "out/index.html"),
        ("relative_existing", "../index.html"),
    ];
    let publishes: Vec<[Value; 2]> = stored
        .iter()
        .map(|(id, _)| plain("10:00", id, id))
        .collect();
    remembered_only(&w, &publishes);
    assert_eq!(w.list("s1").len(), stored.len());

    for (id, path) in stored {
        w.overwrite_stored("page_path", id, path);
    }
    let entries = w.list("s1");

    let offered: Vec<&str> = entries
        .iter()
        .filter(|e| e.has_page)
        .map(|e| e.id.as_str())
        .collect();
    assert_eq!(entries.len(), stored.len());
    assert_eq!(offered, ["ok"]);
}

#[test]
fn a_preview_of_an_earlier_entry_reads_its_page() {
    let w = World::claude("c1");
    let page = w.page("a1.html", "<p>one</p>");
    remembered_only(&w, &[built_in("10:00", "a1", "One", 1, None, &page)]);
    w.list("s1");

    assert_eq!(w.read("a1").as_deref(), Ok("<p>one</p>"));
    assert_eq!(w.read("zz"), Err("artifact not found".to_string()));
}

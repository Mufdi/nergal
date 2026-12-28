use crate::commands::artifacts::{
    ArtifactEntry, ArtifactList, conversation_source, list_core, read_core,
};
use crate::db::Database;
use crate::models::{Session, SessionStatus};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

const SESSION: &str = "s1";
const INDEX: (&str, &str) = ("index.html", "/nowhere/index.html");
pub(crate) const LINK: &str = "https://claude.ai/code/artifact/x1";
const MAX_PAGE_BYTES: u64 = 16 * 1024 * 1024;

struct World {
    tmp: tempfile::TempDir,
    db: Database,
}

impl World {
    fn new(agent_id: &str, conversation: &str) -> Self {
        let db = Database::open_in_memory().unwrap();
        db.create_workspace("ws1", "ws", "/repo").unwrap();
        db.create_session(&Session {
            id: SESSION.into(),
            name: "s".into(),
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
        Self {
            tmp: tempfile::tempdir().unwrap(),
            db,
        }
    }

    fn claude(conversation: &str) -> Self {
        Self::new("claude-code", conversation)
    }

    fn projects(&self) -> PathBuf {
        self.tmp.path().join("projects")
    }

    fn transcript_path(&self, conversation: &str) -> PathBuf {
        self.projects()
            .join("-repo")
            .join(format!("{conversation}.jsonl"))
    }

    fn transcript(&self, conversation: &str, rows: &[Value]) {
        write_rows(&self.transcript_path(conversation), rows);
    }

    fn subagent(&self, conversation: &str, rows: &[Value]) {
        let path = self
            .projects()
            .join("-repo")
            .join(conversation)
            .join("subagents")
            .join("agent-invented.jsonl");
        write_rows(&path, rows);
    }

    fn page(&self, name: &str, body: &str) -> String {
        let path = self.tmp.path().join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, body).unwrap();
        path.to_str().unwrap().to_string()
    }

    fn sized_page(&self, name: &str, bytes: u64) -> String {
        let path = self.page(name, "");
        std::fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_len(bytes)
            .unwrap();
        path
    }

    fn try_list(&self) -> Result<ArtifactList, String> {
        let source = conversation_source(&self.db, SESSION);
        list_core(source.as_ref(), &[self.projects()])
    }

    fn list(&self) -> Vec<ArtifactEntry> {
        self.try_list().unwrap().entries
    }

    fn read(&self, artifact_id: &str) -> Result<String, String> {
        let source = conversation_source(&self.db, SESSION);
        read_core(source.as_ref(), &[self.projects()], artifact_id)
    }
}

pub(crate) fn write_rows(path: &Path, rows: &[Value]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let lines: Vec<String> = rows.iter().map(Value::to_string).collect();
    std::fs::write(path, lines.join("\n") + "\n").unwrap();
}

pub(crate) fn time(hm: &str) -> String {
    format!("2026-12-01T{hm}:00.000Z")
}

fn call(at: &str, call_id: &str, tool: &str, input: Value) -> Value {
    json!({
        "type": "assistant",
        "timestamp": time(at),
        "message": {"role": "assistant", "content": [
            {"type": "tool_use", "id": call_id, "name": tool, "input": input}
        ]}
    })
}

fn result(at: &str, call_id: &str, tool_use_result: Value, is_error: bool) -> Value {
    json!({
        "type": "user",
        "timestamp": time(at),
        "message": {"role": "user", "content": [
            {"type": "tool_result", "tool_use_id": call_id, "is_error": is_error,
             "content": tool_use_result.clone()}
        ]},
        "toolUseResult": tool_use_result
    })
}

/// A publish by the built-in tool: the call and its result.
pub(crate) fn built_in(
    at: &str,
    id: &str,
    title: &str,
    seq: u64,
    link: Option<&str>,
    path: &str,
) -> [Value; 2] {
    let call_id = format!("toolu_{id}_{at}");
    let mut published = json!({
        "artifact_id": id, "title": title, "seq": seq, "path": path,
        "version": format!("ver-{id}-{seq}")
    });
    if let Some(link) = link {
        published["url"] = json!(link);
    }
    [
        call(at, &call_id, "Artifact", json!({"file_path": path})),
        result(at, &call_id, published, false),
    ]
}

/// A publish through the `claude-artifacts` server; `files` are (served name, local path).
pub(crate) fn server(
    at: &str,
    tool: &str,
    id: &str,
    title: &str,
    seq: u64,
    link: Option<&str>,
    files: &[(&str, &str)],
) -> [Value; 2] {
    let call_id = format!("toolu_{id}_{at}");
    let files: Vec<Value> = files
        .iter()
        .map(|(served, path)| json!({"as": served, "path": path}))
        .collect();
    let input = if files.is_empty() {
        json!({"slug": id, "base_version": "v-old", "edits": [{"old_text": "a", "new_text": "b"}]})
    } else {
        json!({"slug": id, "title": title, "files": files})
    };
    let mut published = json!({
        "slug": id, "title": title, "seq": seq, "version": format!("ver-{id}-{seq}")
    });
    if let Some(link) = link {
        published["url"] = json!(link);
    }
    [
        call(
            at,
            &call_id,
            &format!("mcp__claude-artifacts__{tool}"),
            input,
        ),
        result(
            at,
            &call_id,
            json!([{"type": "text", "text": published.to_string()}]),
            false,
        ),
    ]
}

pub(crate) fn user_turn() -> Value {
    json!({"type": "user", "timestamp": time("09:00"),
           "message": {"role": "user", "content": "publish it"}})
}

fn titles(entries: &[ArtifactEntry]) -> Vec<&str> {
    entries.iter().map(|e| e.title.as_str()).collect()
}

fn sorted_ids(entries: &[ArtifactEntry]) -> Vec<&str> {
    let mut ids: Vec<&str> = entries.iter().map(|e| e.id.as_str()).collect();
    ids.sort_unstable();
    ids
}

pub(crate) fn entry<'a>(entries: &'a [ArtifactEntry], id: &str) -> &'a ArtifactEntry {
    entries
        .iter()
        .find(|e| e.id == id)
        .unwrap_or_else(|| panic!("no entry {id} in {entries:?}"))
}

#[test]
fn publishes_of_both_routes_appear_newest_first() {
    let w = World::claude("c1");
    let rows = [
        built_in("10:00", "a1", "Report", 1, None, "/nowhere/report.html"),
        server("11:00", "publish_files", "b2", "Dash", 3, None, &[INDEX]),
    ]
    .concat();
    w.transcript("c1", &rows);

    let entries = w.list();

    assert_eq!(titles(&entries), ["Dash", "Report"]);
    assert_eq!(entries[0].version, "v3");
    assert_eq!(entries[1].version, "v1");
}

#[test]
fn a_newer_publish_replaces_the_older_one() {
    let w = World::claude("c1");
    let rows = [
        built_in("10:00", "a1", "Report", 1, None, "/nowhere/report.html"),
        built_in(
            "12:00",
            "a1",
            "Report final",
            2,
            None,
            "/nowhere/report.html",
        ),
    ]
    .concat();
    w.transcript("c1", &rows);

    let entries = w.list();

    assert_eq!(titles(&entries), ["Report final"]);
    assert_eq!(entries[0].version, "v2");
    assert!(
        entries[0].published_at.starts_with("2026-12-01T12:00:00"),
        "published_at = {}",
        entries[0].published_at
    );
}

#[test]
fn a_publish_without_title_or_revision_gets_the_fallbacks() {
    let w = World::claude("c1");
    w.transcript(
        "c1",
        &[
            call("10:00", "toolu_bare", "Artifact", json!({})),
            result(
                "10:00",
                "toolu_bare",
                json!({"artifact_id": "a1", "version": "0123456789abcdef", "path": "/nowhere/a.html"}),
                false,
            ),
        ],
    );

    let entries = w.list();

    assert_eq!(titles(&entries), ["Untitled artifact"]);
    assert_eq!(entries[0].version, "01234567");
}

#[test]
fn one_artifact_published_by_both_routes_appears_once() {
    let w = World::claude("c1");
    let rows = [
        built_in(
            "10:00",
            "a1",
            "From the tool",
            1,
            Some(LINK),
            "/nowhere/a.html",
        ),
        server(
            "11:00",
            "publish_files",
            "z9",
            "From the server",
            2,
            Some(LINK),
            &[INDEX],
        ),
        built_in("12:00", "n1", "No link one", 1, None, "/nowhere/n1.html"),
        built_in("13:00", "n2", "No link two", 1, None, "/nowhere/n2.html"),
    ]
    .concat();
    w.transcript("c1", &rows);

    let entries = w.list();

    assert_eq!(
        titles(&entries),
        ["No link two", "No link one", "From the server"]
    );
}

#[test]
fn a_continued_conversation_keeps_the_earlier_publishes() {
    let c1_rows = |w: &World| {
        let mut rows = vec![user_turn()];
        rows.extend(built_in("10:00", "a1", "One", 1, None, "/nowhere/1.html"));
        rows.push(json!({"type": "continued-in", "timestamp": time("10:30"),
                         "sessionId": "c1", "continuedInSessionId": "c2"}));
        w.transcript("c1", &rows);
        w.subagent(
            "c1",
            &built_in("10:10", "a2", "Two", 1, None, "/nowhere/2.html"),
        );
    };
    let with_turn = |w: &World| {
        let mut rows = vec![user_turn()];
        rows.extend(built_in("11:00", "b1", "Three", 1, None, "/nowhere/3.html"));
        w.transcript("c2", &rows);
    };

    let w = World::claude("c2");
    c1_rows(&w);
    with_turn(&w);
    let list = w.try_list().unwrap();
    assert_eq!(sorted_ids(&list.entries), ["a1", "a2", "b1"]);
    assert_eq!(list.conversation.as_deref(), Some("c2"));

    let w = World::claude("c2");
    c1_rows(&w);
    w.transcript(
        "c2",
        &[json!({"type": "ai-title", "aiTitle": "t", "sessionId": "c2"})],
    );
    assert_eq!(sorted_ids(&w.list()), ["a1", "a2"]);

    let w = World::claude("c1");
    c1_rows(&w);
    with_turn(&w);
    let list = w.try_list().unwrap();
    assert_eq!(sorted_ids(&list.entries), ["a1", "a2", "b1"]);
    assert_eq!(list.conversation.as_deref(), Some("c1"));
}

#[cfg(unix)]
#[test]
fn a_conversation_without_a_transcript_file() {
    use std::os::unix::fs::PermissionsExt;
    let w = World::claude("c9");
    w.transcript(
        "other",
        &built_in("10:00", "a1", "Other", 1, None, "/nowhere/o.html"),
    );

    let list = w.try_list().unwrap();
    assert!(list.entries.is_empty());

    w.transcript(
        "c9",
        &built_in("10:00", "a2", "Locked", 1, None, "/nowhere/l.html"),
    );
    std::fs::set_permissions(
        w.transcript_path("c9"),
        std::fs::Permissions::from_mode(0o000),
    )
    .unwrap();
    assert!(
        w.try_list().is_err(),
        "an unreadable transcript must fail the request"
    );
}

#[test]
fn a_subagent_publish_is_listed() {
    let w = World::claude("c1");
    w.transcript("c1", &[user_turn()]);
    w.subagent(
        "c1",
        &built_in("10:00", "a1", "Child page", 1, None, "/nowhere/c.html"),
    );

    assert_eq!(titles(&w.list()), ["Child page"]);
}

#[test]
fn reads_and_failed_publishes_add_nothing() {
    let w = World::claude("c1");
    let read = json!({"slug": "r1", "url": LINK, "title": "Only read", "version": "v-read"});
    let mut rows = vec![
        call(
            "10:00",
            "toolu_read",
            "mcp__claude-artifacts__get_artifact",
            json!({"slug": "r1"}),
        ),
        result(
            "10:00",
            "toolu_read",
            json!([{"type": "text", "text": read.to_string()}]),
            false,
        ),
        call(
            "10:01",
            "toolu_view",
            "Artifact",
            json!({"action": "read", "url": LINK}),
        ),
        result(
            "10:01",
            "toolu_view",
            json!({"url": LINK, "content": "<p>x</p>"}),
            false,
        ),
        call(
            "10:02",
            "toolu_fail",
            "Artifact",
            json!({"file_path": "/nowhere/f.html"}),
        ),
        result("10:02", "toolu_fail", json!("Error: publish refused"), true),
        call(
            "10:03",
            "toolu_fail_server",
            "mcp__claude-artifacts__publish_files",
            json!({"slug": "f2", "files": [{"as": "index.html", "path": "/nowhere/f.html"}]}),
        ),
        result("10:03", "toolu_fail_server", json!("Error: conflict"), true),
    ];
    w.transcript("c1", &rows);
    assert_eq!(titles(&w.list()), Vec::<&str>::new());

    rows.extend(built_in("11:00", "a1", "Real", 1, None, "/nowhere/a.html"));
    w.transcript("c1", &rows);
    assert_eq!(titles(&w.list()), ["Real"]);
}

#[test]
fn a_codex_session() {
    let rows = built_in("10:00", "a1", "Report", 1, None, "/nowhere/a.html");
    let codex = World::new("codex", "c1");
    codex.transcript("c1", &rows);
    let claude = World::claude("c1");
    claude.transcript("c1", &rows);

    assert!(codex.list().is_empty());
    assert_eq!(titles(&claude.list()), ["Report"]);
}

#[test]
fn foreign_links_are_dropped() {
    let w = World::claude("c1");
    let links = [
        ("ok", LINK),
        ("suffix", "https://claude.ai.evil.example/a"),
        ("plain", "http://claude.ai/a"),
        ("userinfo", "https://u@claude.ai/a"),
        ("port", "https://claude.ai:8443/a"),
        ("script", "javascript:alert(1)"),
    ];
    let rows: Vec<Value> = links
        .iter()
        .enumerate()
        .flat_map(|(i, (id, link))| {
            built_in(
                &format!("10:0{i}"),
                id,
                id,
                1,
                Some(link),
                "/nowhere/a.html",
            )
        })
        .collect();
    w.transcript("c1", &rows);

    let entries = w.list();

    assert_eq!(entries.len(), links.len());
    assert_eq!(entry(&entries, "ok").url.as_deref(), Some(LINK));
    for (id, link) in &links[1..] {
        assert_eq!(entry(&entries, id).url, None, "{link} was accepted");
    }
}

#[test]
fn preview_availability_follows_the_local_file() {
    let w = World::claude("c1");
    let ok = w.page("ok.html", "<p>twenty bytes..</p>");
    let deleted = w.page("deleted.html", "<p>gone</p>");
    std::fs::remove_file(&deleted).unwrap();
    let manifest = w.page("canvas.json", "{}");
    let huge = w.sized_page("huge.html", MAX_PAGE_BYTES + 1);
    // "../index.html" exists from the test's working directory, so resolving it would show.
    let pages = [
        ("ok", ok.as_str()),
        ("deleted", deleted.as_str()),
        ("json", manifest.as_str()),
        ("huge", huge.as_str()),
        ("relative", "out/index.html"),
        ("relative_existing", "../index.html"),
    ];
    let rows: Vec<Value> = pages
        .iter()
        .enumerate()
        .flat_map(|(i, (id, path))| built_in(&format!("10:0{i}"), id, id, 1, None, path))
        .collect();
    w.transcript("c1", &rows);

    let list = w.try_list().unwrap();

    let offered: Vec<&str> = list
        .entries
        .iter()
        .filter(|e| e.has_page)
        .map(|e| e.id.as_str())
        .collect();
    assert_eq!(list.entries.len(), pages.len());
    assert_eq!(offered, ["ok"]);
    assert_eq!(w.read("ok").as_deref(), Ok("<p>twenty bytes..</p>"));
    for (id, _) in &pages[1..] {
        assert!(w.read(id).is_err(), "{id} was read");
    }
    let reply = serde_json::to_string(&list).unwrap();
    let local = w.tmp.path().to_str().unwrap();
    assert!(
        !reply.contains(local),
        "a local path left the backend: {reply}"
    );
}

#[test]
fn a_page_of_exactly_sixteen_mebibytes_with_htm_offers_a_preview() {
    let w = World::claude("c1");
    let page = w.sized_page("full.htm", MAX_PAGE_BYTES);
    w.transcript("c1", &built_in("10:00", "a1", "Full", 1, None, &page));

    assert!(entry(&w.list(), "a1").has_page);
    assert_eq!(w.read("a1").map(|p| p.len() as u64), Ok(MAX_PAGE_BYTES));
}

#[test]
fn an_edit_without_a_local_file_drops_the_preview() {
    for edit_tool in ["edit_version", "publish_version"] {
        let w = World::claude("c1");
        let index = w.page("b2/index.html", "<p>b2</p>");
        let other = w.page("c3/index.html", "<p>c3</p>");
        let style = w.page("c3/style.css", "p{}");
        let rows = [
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
            server("11:00", edit_tool, "b2", "B", 2, None, &[]),
            server(
                "11:01",
                "publish_files",
                "c3",
                "C",
                2,
                None,
                &[("style.css", &style)],
            ),
        ]
        .concat();
        w.transcript("c1", &rows);

        let entries = w.list();

        assert_eq!(entry(&entries, "b2").version, "v2", "{edit_tool}");
        assert!(!entry(&entries, "b2").has_page, "{edit_tool}");
        assert!(entry(&entries, "c3").has_page, "{edit_tool}");
    }
}

#[test]
fn a_second_page_does_not_replace_the_entry_page() {
    let w = World::claude("c1");
    let index = w.page("index.html", "<p>entry page</p>");
    let about = w.page("about.html", "<p>about page</p>");
    let rows = [
        server(
            "10:00",
            "publish_files",
            "c3",
            "C",
            1,
            None,
            &[("index.html", &index)],
        ),
        server(
            "11:00",
            "publish_files",
            "c3",
            "C",
            2,
            None,
            &[("about.html", &about)],
        ),
    ]
    .concat();
    w.transcript("c1", &rows);

    assert_eq!(w.read("c3").as_deref(), Ok("<p>entry page</p>"));
}

#[test]
fn a_preview_of_an_unlisted_artifact_is_refused() {
    let w = World::claude("c1");
    let page = w.page("a1.html", "<p>a1</p>");
    w.transcript("c1", &built_in("10:00", "a1", "Report", 1, None, &page));

    assert_eq!(w.read("zz"), Err("artifact not found".to_string()));
    assert_eq!(w.read(&page), Err("artifact not found".to_string()));
}

#[test]
fn a_part_sent_by_the_built_in_tool_is_not_the_page() {
    let w = World::claude("c1");
    let card = w.page("one.html", "<p>one card</p>");
    let index = w.page("site/index.html", "<p>entry page</p>");
    let about = w.page("site/about.html", "<p>about page</p>");
    let part = |at: &str, id: &str, served: &str, path: &str| {
        let mut rows = built_in(at, id, id, 1, None, path);
        rows[1]["toolUseResult"]["files_written"] = json!([{"path": served}]);
        rows
    };
    let rows = [
        part("10:00", "d4", "cards/one.html", &card),
        part("10:01", "e5", "index.html", &index),
        part("10:02", "e5", "about.html", &about),
    ]
    .concat();
    w.transcript("c1", &rows);

    assert!(!entry(&w.list(), "d4").has_page);
    assert_eq!(w.read("e5").as_deref(), Ok("<p>entry page</p>"));
}

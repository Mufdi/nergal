use super::*;
use crate::ctl::auto_approve::run_auto_approve;
use crate::ctl::fake_host::{TestEnv, init_git_repo, session_row};
use crate::models::LaunchOptions;
use std::sync::{Arc, Mutex};

const CONTROL_ON: AgentControlConfig = AgentControlConfig {
    enabled: true,
    free_mode: false,
};
const CONTROL_FREE: AgentControlConfig = AgentControlConfig {
    enabled: true,
    free_mode: true,
};

#[derive(Default)]
struct EmitLog {
    events: Mutex<Vec<String>>,
}

impl SessionDelivery for EmitLog {
    fn wake_idle(&self, _: &str, _: &str, _: SettleCallback) -> anyhow::Result<()> {
        Ok(())
    }
    fn ready_for_wake(&self, _: &str) -> Option<crate::agents::state::OwnerKey> {
        Some(crate::agents::state::OwnerKey::NoOwner)
    }
    fn emit(&self, event: &str, _: serde_json::Value) {
        self.events.lock().unwrap().push(event.to_string());
    }
    fn emit_handle(&self) -> crate::mcp::delivery::EmitHandle {
        Box::new(|_, _| {})
    }
}

struct Fixture {
    env: TestEnv,
    ctx: DaemonContext,
    emits: Arc<EmitLog>,
}

fn fixture() -> Fixture {
    let env = TestEnv::new(CONTROL_ON);
    let repo = env.dir.path().join("repo-w1");
    init_git_repo(&repo);
    env.ctx
        .with_db(|db| db.create_workspace("W1", "w1", &repo.to_string_lossy()))
        .unwrap();
    env.seed_session("T", "W1", "target");
    let emits = Arc::new(EmitLog::default());
    let ctx = DaemonContext {
        delivery: emits.clone(),
        ..env.ctx.clone()
    };
    Fixture { env, ctx, emits }
}

fn on() -> AgentWorktreesConfig {
    AgentWorktreesConfig {
        enabled: true,
        ..Default::default()
    }
}

fn options(json: serde_json::Value) -> Option<LaunchOptions> {
    Some(serde_json::from_value(json).unwrap())
}

fn create(f: &Fixture, control: &AgentControlConfig, launch: Option<LaunchOptions>) -> Value {
    create_worktree_session(
        &f.ctx,
        &on(),
        control,
        "R",
        "W1",
        "do it",
        None,
        None,
        launch,
    )
}

fn resume(f: &Fixture, control: &AgentControlConfig) -> Value {
    request_session_resume(&f.ctx, &on(), control, "R", "T", None, false)
}

fn request_id(v: &Value) -> String {
    v["pending_request_id"].as_str().unwrap().to_string()
}

fn gate_requested(f: &Fixture) -> bool {
    f.emits
        .events
        .lock()
        .unwrap()
        .iter()
        .any(|e| e == "worktree:request")
}

#[test]
fn request_approved_at_once() {
    let f = fixture();

    let v = create(&f, &CONTROL_ON, None);

    assert_eq!(v["status"], "pending");
    assert_eq!(v["auto_approve"], true);
    let id = request_id(&v);
    assert!(!gate_requested(&f), "no worktree:request is emitted");
    assert_eq!(f.env.host.spawned_ids(), vec![id.clone()]);
    assert!(f.ctx.worktree_gate.list_pending().is_empty());
    assert!(f.ctx.worktree_gate.get_auto_inflight(&id).is_some());
}

#[test]
fn an_escalation_input_waits_in_the_gate() {
    let f = fixture();

    let v = create(
        &f,
        &CONTROL_ON,
        options(json!({"permission_preset": "bypass"})),
    );

    assert_eq!(v["status"], "pending");
    assert_eq!(v["auto_approve"], false);
    assert!(gate_requested(&f));
    assert_eq!(f.ctx.worktree_gate.list_pending().len(), 1);
    assert!(f.env.host.spawned_ids().is_empty());
}

#[test]
fn free_mode_approves_escalation_inputs() {
    let f = fixture();

    let v = create(
        &f,
        &CONTROL_FREE,
        options(json!({"startup_command": "pnpm install"})),
    );

    assert_eq!(v["auto_approve"], true);
    assert_eq!(f.env.host.spawned_ids(), vec![request_id(&v)]);
}

#[test]
fn auto_mode_cannot_bypass_the_gate() {
    let f = fixture();

    let v = create(&f, &AgentControlConfig::default(), None);

    assert_eq!(v["status"], "pending");
    assert_eq!(v["auto_approve"], false);
    assert!(gate_requested(&f));
    assert!(f.env.host.spawned_ids().is_empty());
}

#[test]
fn a_resume_is_approved_at_once() {
    let f = fixture();

    let v = resume(&f, &CONTROL_ON);

    assert_eq!(v["status"], "pending");
    assert_eq!(v["auto_approve"], true);
    assert_eq!(f.env.host.spawned_ids(), vec![request_id(&v)]);
    assert!(!gate_requested(&f));
}

#[test]
fn webview_not_ready_sends_the_request_to_the_gate() {
    let f = fixture();
    f.env.host.set_ready(false);

    let v = create(&f, &CONTROL_ON, None);

    assert_eq!(v["auto_approve"], false);
    assert_eq!(f.ctx.worktree_gate.list_pending().len(), 1);
    assert!(f.env.host.spawned_ids().is_empty());
}

#[test]
fn the_worktree_cap_sends_the_request_to_the_gate() {
    let f = fixture();
    let capped = AgentWorktreesConfig {
        soft_worktree_cap: 1,
        ..on()
    };

    let v = create_worktree_session(
        &f.ctx,
        &capped,
        &CONTROL_ON,
        "R",
        "W1",
        "do it",
        None,
        None,
        None,
    );

    assert_eq!(
        v["auto_approve"], false,
        "the repo already holds its main worktree"
    );
    assert_eq!(f.ctx.worktree_gate.list_pending().len(), 1);
}

#[test]
fn many_worktrees_without_a_cap_are_approved_at_once() {
    let f = fixture();
    let repo = f.env.dir.path().join("repo-w1");
    for n in 1..9 {
        let added = std::process::Command::new("git")
            .args(["worktree", "add", "-q", "--detach"])
            .arg(f.env.dir.path().join(format!("wt-{n}")))
            .current_dir(&repo)
            .output()
            .unwrap();
        assert!(added.status.success(), "git worktree add failed");
    }
    assert_eq!(crate::worktree::list_worktrees(&repo).unwrap().len(), 9);

    let v = create(&f, &CONTROL_ON, None);

    assert_eq!(v["auto_approve"], true);
    assert!(f.ctx.worktree_gate.list_pending().is_empty());
}

#[test]
fn spawn_rate_sends_the_request_to_the_gate() {
    let f = fixture();

    for _ in 0..3 {
        assert_eq!(create(&f, &CONTROL_ON, None)["auto_approve"], true);
        f.env.host.drop_spawned_tickets();
    }
    for _ in 0..3 {
        assert_eq!(resume(&f, &CONTROL_ON)["auto_approve"], true);
        f.env.host.drop_spawned_tickets();
    }

    assert_eq!(create(&f, &CONTROL_ON, None)["auto_approve"], false);
    assert_eq!(resume(&f, &CONTROL_ON)["auto_approve"], false);
    assert_eq!(f.ctx.worktree_gate.list_pending().len(), 2);
}

#[test]
fn an_unreadable_worktree_count_sends_the_request_to_the_gate() {
    let f = fixture();
    f.env.seed_workspace("W2");

    let v = create_worktree_session(
        &f.ctx,
        &on(),
        &CONTROL_ON,
        "R",
        "W2",
        "do it",
        None,
        None,
        None,
    );

    assert_eq!(v["status"], "pending");
    assert_eq!(v["auto_approve"], false);
    assert_eq!(f.ctx.worktree_gate.list_pending().len(), 1);
}

#[test]
fn the_in_flight_ticket_is_passed_on_and_held() {
    let f = fixture();

    let v = create(&f, &CONTROL_ON, None);

    assert_eq!(v["auto_approve"], true);
    assert_eq!(f.env.host.spawned_ticket_count(), 1);
    assert_eq!(f.ctx.ctl.spawn_guard.in_flight("R"), 1);
    f.env.host.drop_spawned_tickets();
    assert_eq!(f.ctx.ctl.spawn_guard.in_flight("R"), 0);
}

#[test]
fn earlier_request_is_not_swept() {
    let f = fixture();
    let v = create(&f, &AgentControlConfig::default(), None);
    let id = request_id(&v);

    f.env.set_control(CONTROL_ON);
    let taken = f.ctx.worktree_gate.due_timeouts(now_secs());

    assert!(taken.is_empty());
    assert!(matches!(
        f.ctx.worktree_gate.status(&id),
        WorktreeRequestState::Pending
    ));
    assert_eq!(f.ctx.worktree_gate.list_pending().len(), 1);
    assert!(f.env.host.spawned_ids().is_empty());
}

#[test]
fn an_extra_auto_approve_launch_option_changes_nothing() {
    let f = fixture();

    let v = create(
        &f,
        &AgentControlConfig::default(),
        options(json!({"permission_preset": "auto", "auto_approve": true})),
    );

    assert_eq!(v["auto_approve"], false);
    assert_eq!(f.ctx.worktree_gate.list_pending().len(), 1);
    assert!(f.env.host.spawned_ids().is_empty());
}

#[tokio::test]
async fn an_auto_approved_request_is_never_listed_and_stays_pending_until_it_resolves() {
    let f = fixture();
    let v = create(&f, &CONTROL_ON, None);
    let id = request_id(&v);
    let req = f.ctx.worktree_gate.get_auto_inflight(&id).unwrap();
    let gate = f.ctx.worktree_gate.clone();

    assert!(gate.list_pending().is_empty());
    assert!(gate.due_timeouts(now_secs() + 10_000_000).is_empty());
    assert!(matches!(
        gate.cancel(&id, "R"),
        WorktreeRequestState::Pending
    ));
    assert!(matches!(gate.status(&id), WorktreeRequestState::Pending));

    let observed: Arc<Mutex<Vec<(bool, bool)>>> = Arc::new(Mutex::new(Vec::new()));
    let (seen, gate_inside) = (observed.clone(), gate.clone());
    f.env.host.set_approve(move |id| {
        let pending = matches!(gate_inside.status(id), WorktreeRequestState::Pending);
        let held = gate_inside.get_auto_inflight(id).is_some();
        seen.lock().unwrap().push((pending, held));
        let session = session_row("built-1", "W1", "agent worktree");
        gate_inside.resolve(
            id,
            WorktreeRequestState::Approved {
                session_id: session.id.clone(),
            },
        );
        Ok(session)
    });

    run_auto_approve(&*f.env.host, &f.env.ctx.ctl.config, &req, None).await;

    assert_eq!(
        *observed.lock().unwrap(),
        vec![(true, true)],
        "pending while the core runs"
    );
    assert!(matches!(
        gate.status(&id),
        WorktreeRequestState::Approved { .. }
    ));
    assert!(
        gate.get_auto_inflight(&id).is_none(),
        "resolve removes the entry"
    );
}

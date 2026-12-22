use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use serde_json::json;

use super::git_files_support::*;
use crate::plan_state::{PlanStateManager, SharedPlanState};

#[tokio::test]
async fn approve_fails_when_only_the_plan_content_changed_while_the_dialog_is_open() {
    let mut gf = Gf::new(ON);
    gf.workspace("W1");
    gf.session("S1", "W1");
    let plans_dir = gf.root().join("plans");
    std::fs::create_dir_all(&plans_dir).unwrap();
    let plans: SharedPlanState = Arc::new(Mutex::new(PlanStateManager::new(plans_dir.clone())));
    let shared = plans.clone();
    gf.runtime(|ctl| ctl.with_plans(shared));
    let plan_file: PathBuf = plans_dir.join("review.md");
    {
        let mut mgr = plans.lock().unwrap();
        let runtime = mgr.get_or_create("S1");
        runtime.set_review_plan(plan_file.clone(), "# Before\n".to_string());
    }
    let fifo = gf.dirs.ipc_dir.join("r1.fifo");
    make_fifo(&fifo);
    gf.env
        .ctx
        .agents
        .claude_code
        .register_pending_plan_fifo("S1", fifo.clone());
    let reader = fifo_reader(&fifo);
    let edited = plans.clone();
    let edited_file = plan_file.clone();
    gf.script(crate::ctl::fake_host::ConfirmStep::Do(
        Box::new(move || {
            let mut mgr = edited.lock().unwrap();
            mgr.get_or_create("S1")
                .set_review_plan(edited_file.clone(), "# After\n".to_string());
        }),
        crate::ctl::host::ConfirmOutcome::Allow,
    ));

    let out = gf.run(&caller("S1"), "plan.approve", json!({})).await;

    assert_eq!(reason(&out), "plan_changed", "{out}");
    assert!(
        gf.env
            .ctx
            .agents
            .claude_code
            .peek_pending_plan_fifo("S1")
            .is_some(),
        "the registration survives"
    );
    drop(reader);
}

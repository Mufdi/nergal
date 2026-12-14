use super::{Coverage, SHORTCUT_ACTIONS};
use crate::ctl::commands::ui_actions::{ACTIONS, ActionClass};

#[test]
fn the_ledger_and_the_ui_action_table_classify_every_shortcut_the_same_way() {
    for action in ACTIONS {
        let entry = SHORTCUT_ACTIONS
            .iter()
            .find(|(id, _)| *id == action.id)
            .map(|(_, coverage)| coverage);
        let expected = if action.id == "open-clickup" {
            Coverage::Frozen
        } else {
            match (action.class, action.replaced_by) {
                (ActionClass::Excluded, Some(command)) => Coverage::Covered(command),
                (ActionClass::Excluded, None) => Coverage::NotAgentFacing(""),
                _ => Coverage::Covered("ui.action"),
            }
        };
        let agrees = match (entry, &expected) {
            (Some(Coverage::NotAgentFacing(_)), Coverage::NotAgentFacing(_)) => true,
            (Some(found), wanted) => found == wanted,
            (None, _) => false,
        };
        assert!(
            agrees,
            "shortcut `{}` is {:?} in the ledger but the ui.action table says {:?}. Fix: make the entry in ctl/coverage.rs SHORTCUT_ACTIONS agree with its row in ctl/commands/ui_actions.rs (runnable: Covered(\"ui.action\"), excluded: its replacing command or NotAgentFacing, ClickUp: Frozen)",
            action.id, entry, expected
        );
    }
}

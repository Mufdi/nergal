use super::calls::{CallState, EvalStep, evaluation_step};
use super::host::{EngineValue, HostError};

const KEPT_NOTHING: &str = "the page kept no result for this call";

#[test]
fn a_page_that_breaks_promise_prototype_then_does_not_break_evaluate() {
    assert_eq!(
        evaluation_step(CallState::Gone, "v2"),
        EvalStep::Settled(Ok(EngineValue::Json("2".to_string())))
    );
    assert_eq!(
        evaluation_step(CallState::Pending, "v2"),
        EvalStep::Settled(Ok(EngineValue::Json("2".to_string())))
    );
}

#[test]
fn a_kept_undefined_or_error_settles_whatever_the_state() {
    for state in [CallState::Pending, CallState::Done, CallState::Gone] {
        assert_eq!(
            evaluation_step(state, "u"),
            EvalStep::Settled(Ok(EngineValue::Undefined))
        );
    }
    assert_eq!(
        evaluation_step(CallState::Pending, "escript error: boom"),
        EvalStep::Settled(Err(HostError::Engine("script error: boom".to_string())))
    );
}

#[test]
fn an_unkept_result_waits_while_the_call_is_pending() {
    assert_eq!(evaluation_step(CallState::Pending, ""), EvalStep::Wait);
    assert_eq!(evaluation_step(CallState::Pending, "x"), EvalStep::Wait);
}

#[test]
fn an_unkept_result_of_a_finished_call_is_refused() {
    assert_eq!(
        evaluation_step(CallState::Done, ""),
        EvalStep::Settled(Err(HostError::Engine(KEPT_NOTHING.to_string())))
    );
}

#[test]
fn an_unkept_result_of_a_gone_document_reports_it() {
    assert_eq!(
        evaluation_step(CallState::Gone, ""),
        EvalStep::Settled(Err(HostError::DocumentGone))
    );
}

#[test]
fn an_unkept_result_of_a_failed_call_reports_that_failure() {
    assert_eq!(
        evaluation_step(CallState::Failed(HostError::NoRuntime), ""),
        EvalStep::Settled(Err(HostError::NoRuntime))
    );
}

#[test]
fn a_missing_recorder_on_a_finished_call_reports_the_missing_runtime() {
    assert_eq!(
        evaluation_step(CallState::Done, "m"),
        EvalStep::Settled(super::calls::settle_evaluation("m"))
    );
}

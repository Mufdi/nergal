use super::ResumeTraits;
use crate::agents::state::AgentRuntimeState;

const DEFAULT: ResumeTraits = ResumeTraits {
    takes_launch_prompt: true,
    agent_revive_needs_stored_id: false,
};

#[test]
fn an_agent_without_an_override_takes_a_launch_prompt_and_needs_no_stored_id() {
    let state = AgentRuntimeState::bootstrap().unwrap();

    for agent in ["claude-code", "opencode", "pi"] {
        assert_eq!(state.resume_traits_for(agent), DEFAULT, "{agent}");
    }
}

#[test]
fn codex_takes_no_launch_prompt_and_needs_a_stored_id() {
    let state = AgentRuntimeState::bootstrap().unwrap();

    assert_eq!(
        state.resume_traits_for("codex"),
        ResumeTraits {
            takes_launch_prompt: false,
            agent_revive_needs_stored_id: true,
        }
    );
}

#[test]
fn an_unknown_or_invalid_agent_falls_back_to_the_default() {
    let state = AgentRuntimeState::bootstrap().unwrap();

    assert_eq!(state.resume_traits_for("no-such-agent"), DEFAULT);
    assert_eq!(state.resume_traits_for("Not Valid!"), DEFAULT);
}

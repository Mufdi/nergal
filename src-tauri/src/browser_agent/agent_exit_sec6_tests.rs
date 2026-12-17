use super::commands::agent_exited;
use super::fake_host::rig;
use super::host::BrowserAgentHost;

#[test]
fn the_browser_permission_is_revoked_when_the_agent_process_exits() {
    let rig = rig();
    rig.fake.set_on("s1", true);
    rig.fake.set_on("s2", true);

    agent_exited(&*rig.fake, "s1");

    assert!(!rig.fake.is_on("s1"));
    assert!(rig.fake.is_on("s2"), "another session keeps its permission");
}

#[test]
fn the_permission_goes_through_the_host_revoke_that_tells_the_toolbar() {
    let rig = rig();
    rig.fake.set_on("s1", true);

    agent_exited(&*rig.fake, "s1");

    assert_eq!(rig.fake.revoked(), vec!["s1".to_string()]);
}

#[test]
fn an_agent_that_never_had_the_permission_emits_nothing_when_it_exits() {
    let rig = rig();

    agent_exited(&*rig.fake, "s1");

    assert!(rig.fake.revoked().is_empty());
}

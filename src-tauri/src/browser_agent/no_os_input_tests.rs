#[test]
fn no_os_input_dependency() {
    let manifest = include_str!("../../Cargo.toml");

    for crate_name in ["enigo", "rdev", "uinput", "xdotool"] {
        let declared = manifest.lines().any(|line| {
            let line = line.trim_start();
            !line.starts_with('#')
                && line
                    .strip_prefix(crate_name)
                    .is_some_and(|rest| rest.trim_start().starts_with('=') || rest.starts_with('.'))
        });
        assert!(
            !declared,
            "Cargo.toml must not depend on `{crate_name}`: the agent acts through page events only"
        );
    }
}

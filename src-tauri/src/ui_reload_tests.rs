use super::*;

#[test]
fn each_crash_marks_the_address_once() {
    let marked = "tauri://localhost/?nergal-reload=crash";

    for current in ["tauri://localhost/", marked] {
        assert_eq!(
            crash_reload_address(current).as_deref(),
            Some(marked),
            "from {current}"
        );
    }
}

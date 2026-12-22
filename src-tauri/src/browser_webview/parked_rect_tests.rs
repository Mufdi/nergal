use std::time::Instant;

use super::bounds::Rect;
use super::registry::BrowserWebviewRegistry;
use super::registry_tests::live;
use super::visibility::Visibility;

const SHOWN: Rect = Rect {
    x: 10,
    y: 20,
    w: 712,
    h: 1186,
};
const COLLAPSED: Rect = Rect {
    x: 0,
    y: 0,
    w: 0,
    h: 0,
};

fn size_of_parked_plan(registry: &BrowserWebviewRegistry, tab: &str) -> (i32, i32) {
    let plan = registry
        .begin_apply(tab, Instant::now())
        .expect("a live tab has a plan");
    assert_eq!(plan.visibility, Visibility::Parked);
    (plan.rect.w, plan.rect.h)
}

#[test]
fn a_page_with_the_panel_collapsed_keeps_its_size() {
    let registry = BrowserWebviewRegistry::new();
    live(&registry, "bt-1", "s1");
    registry.apply_state_if_newer("bt-1", 101, SHOWN, true);
    let shown = registry.begin_apply("bt-1", Instant::now()).unwrap();
    assert_eq!(shown.visibility, Visibility::Visible);

    registry.add_lease("bt-1");
    registry.apply_state_if_newer("bt-1", 102, COLLAPSED, false);

    assert_eq!(size_of_parked_plan(&registry, "bt-1"), (712, 1186));
}

#[test]
fn a_tab_never_shown_lays_out_at_1280_by_800() {
    let registry = BrowserWebviewRegistry::new();
    live(&registry, "bt-1", "s1");
    registry.add_lease("bt-1");
    registry.apply_state_if_newer("bt-1", 101, COLLAPSED, false);

    assert_eq!(size_of_parked_plan(&registry, "bt-1"), (1280, 800));
}

#[test]
fn a_desired_rectangle_of_at_least_200_by_150_is_kept_when_parked() {
    let registry = BrowserWebviewRegistry::new();
    live(&registry, "bt-1", "s1");
    registry.apply_state_if_newer("bt-1", 101, SHOWN, true);
    registry.begin_apply("bt-1", Instant::now());

    registry.add_lease("bt-1");
    let large = Rect {
        x: 0,
        y: 0,
        w: 900,
        h: 700,
    };
    registry.apply_state_if_newer("bt-1", 102, large, false);

    assert_eq!(size_of_parked_plan(&registry, "bt-1"), (900, 700));
}

#[test]
fn a_visible_rectangle_below_200_by_150_is_not_remembered() {
    let registry = BrowserWebviewRegistry::new();
    live(&registry, "bt-1", "s1");
    registry.apply_state_if_newer("bt-1", 101, SHOWN, true);
    registry.begin_apply("bt-1", Instant::now());
    let tiny = Rect {
        x: 0,
        y: 0,
        w: 150,
        h: 100,
    };
    registry.apply_state_if_newer("bt-1", 102, tiny, true);
    registry.begin_apply("bt-1", Instant::now());

    registry.add_lease("bt-1");
    registry.apply_state_if_newer("bt-1", 103, COLLAPSED, false);

    assert_eq!(size_of_parked_plan(&registry, "bt-1"), (712, 1186));
}

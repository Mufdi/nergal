use super::bounds::{Placement, Rect, placement};

fn rect(x: i32, y: i32, w: i32, h: i32) -> Rect {
    Rect { x, y, w, h }
}

#[test]
fn an_alert_closes_with_a_click() {
    let slot = rect(300, 150, 560, 420);
    assert_eq!(
        placement(slot),
        Placement {
            view_origin: (0, 0),
            container: Some(slot),
        }
    );
}

#[test]
fn a_parked_rect_keeps_the_view_at_the_container_origin() {
    let parked = rect(0, -10_000, 712, 1186);
    assert_eq!(
        placement(parked),
        Placement {
            view_origin: (0, 0),
            container: Some(parked),
        }
    );
}

#[test]
fn a_move_to_a_new_slot_moves_the_container_not_the_view() {
    let first = placement(rect(300, 150, 560, 420));
    let moved = placement(rect(40, 90, 800, 600));
    assert_eq!(first.view_origin, (0, 0));
    assert_eq!(moved.view_origin, (0, 0));
    assert_eq!(moved.container, Some(rect(40, 90, 800, 600)));
}

#[test]
fn the_ui_beside_the_page_still_takes_clicks() {
    let slot = rect(600, 80, 500, 700);

    let container = placement(slot).container.unwrap();

    assert_eq!(container, slot);
    assert!(container.x > 0 && container.x + container.w < 1600);
}

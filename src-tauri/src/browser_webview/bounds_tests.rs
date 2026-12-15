use super::bounds::{Bounds, Rect, normalize};

const WINDOW_W: i32 = 1000;
const WINDOW_H: i32 = 700;

#[test]
fn rectangle_is_clamped_to_the_window() {
    let pushed = Rect {
        x: 900,
        y: 50,
        w: 300,
        h: 900,
    };

    assert_eq!(
        normalize(pushed, WINDOW_W, WINDOW_H),
        Bounds::Show(Rect {
            x: 900,
            y: 50,
            w: 100,
            h: 650
        })
    );
}

#[test]
fn collapsed_slot_hides_the_child() {
    let collapsed_width = Rect {
        x: 600,
        y: 80,
        w: 0,
        h: 700,
    };
    let collapsed_height = Rect {
        x: 600,
        y: 80,
        w: 500,
        h: 1,
    };

    assert_eq!(normalize(collapsed_width, WINDOW_W, WINDOW_H), Bounds::Hide);
    assert_eq!(
        normalize(collapsed_height, WINDOW_W, WINDOW_H),
        Bounds::Hide
    );
}

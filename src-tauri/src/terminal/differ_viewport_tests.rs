use super::*;

fn snapshot(viewport_top: i64, reflow_epoch: u64) -> GridSnapshot {
    GridSnapshot {
        cols: 3,
        rows: vec![vec![CellSnapshot::default(); 3]; 2],
        cursor: CursorSnapshot {
            x: 0,
            y: 0,
            visible: true,
            shape: CursorStyle::Block,
            blink: false,
        },
        title: None,
        scroll_offset: 0,
        is_alt_screen: false,
        mouse_tracking: false,
        images: vec![],
        wrapped: vec![],
        viewport_top,
        reflow_epoch,
    }
}

#[test]
fn a_changed_viewport_top_alone_emits_an_update_that_carries_it() {
    let mut differ = GridDiffer::new();
    assert!(differ.compute_update("s", &snapshot(10, 0)).is_some());
    assert!(differ.compute_update("s", &snapshot(10, 0)).is_none());

    let update = differ
        .compute_update("s", &snapshot(7, 0))
        .expect("a moved viewport must emit even with identical rows");
    assert_eq!(update.viewport_top, 7);
}

#[test]
fn a_changed_reflow_epoch_alone_emits_an_update_that_carries_it() {
    let mut differ = GridDiffer::new();
    assert!(differ.compute_update("s", &snapshot(10, 0)).is_some());

    let update = differ
        .compute_update("s", &snapshot(10, 1))
        .expect("a reflow must emit even with identical rows");
    assert_eq!(update.reflow_epoch, 1);
}

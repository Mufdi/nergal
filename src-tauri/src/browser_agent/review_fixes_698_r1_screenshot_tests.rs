use serde_json::json;

use super::engine_host::{engine_rig, opaque_white};
use super::fake_host::ScriptedCall;
use super::host::{RawSnapshot, SnapshotRegion};
use super::screenshot::{
    CropPlan, PixelRect, SURFACE_AREA_BUDGET, check_surface_area, plan_output_sized, render,
};

#[test]
fn a_document_as_wide_as_it_is_tall_is_not_captured_whole() {
    let plan = plan_output_sized(1000, 700, 1.0, 32_767.0, 10_000.0, true, None);

    assert_eq!(plan.region, SnapshotRegion::Visible);
    assert!(plan.truncated);
}

#[test]
fn the_area_counts_device_pixels() {
    let plan = plan_output_sized(2000, 1400, 2.0, 12_000.0, 3_000.0, true, None);

    assert_eq!(plan.region, SnapshotRegion::Visible);
    assert!(plan.truncated);
}

#[test]
fn an_ordinary_long_page_is_still_captured_whole() {
    let plan = plan_output_sized(1000, 700, 1.0, 1000.0, 5_000.0, true, None);

    assert_eq!(plan.region, SnapshotRegion::FullDocument);
    assert!(!plan.truncated);
}

#[test]
fn a_surface_over_the_budget_is_refused_before_any_copy() {
    assert!(check_surface_area(32_767, 16_000).is_err());
    assert!(check_surface_area(1_000, 700).is_ok());
    assert!(u64::from(8_000u32) * 8_000 <= SURFACE_AREA_BUDGET);
}

#[test]
fn render_refuses_an_oversized_snapshot_without_touching_its_pixels() {
    let raw = RawSnapshot {
        width: 10_000,
        height: 10_000,
        argb32: Vec::new(),
    };
    let plan = CropPlan {
        region: SnapshotRegion::Visible,
        crop: PixelRect {
            x: 0,
            y: 0,
            w: 10,
            h: 10,
        },
        out_w: 10,
        out_h: 10,
        truncated: false,
    };

    let error = render(&raw, &plan).expect_err("over the budget");

    assert!(error.contains("too large"), "{error}");
}

#[test]
fn only_the_crop_rectangle_is_converted() {
    let mut argb32 = Vec::new();
    for pixel in 0..8u8 {
        argb32.extend_from_slice(&[pixel, pixel, pixel, 255]);
    }
    let raw = RawSnapshot {
        width: 4,
        height: 2,
        argb32,
    };
    let plan = CropPlan {
        region: SnapshotRegion::Visible,
        crop: PixelRect {
            x: 1,
            y: 1,
            w: 2,
            h: 1,
        },
        out_w: 2,
        out_h: 1,
        truncated: false,
    };

    let rendered = render(&raw, &plan).expect("a rendered crop");
    let picture = image::load_from_memory(&rendered.bytes)
        .expect("a PNG")
        .to_rgba8();

    assert_eq!((picture.width(), picture.height()), (2, 1));
    assert_eq!(picture.get_pixel(0, 0).0, [5, 5, 5, 255]);
    assert_eq!(picture.get_pixel(1, 0).0, [6, 6, 6, 255]);
}

#[tokio::test(start_paused = true)]
async fn a_wide_page_asks_the_engine_for_the_visible_region_only() {
    let engine = engine_rig();
    engine.fake.script(ScriptedCall::json(
        &json!({
            "ok": true, "x": 0.0, "y": 0.0, "width": 1000, "height": 700,
            "devicePixelRatio": 1.0, "scrollHeight": 10000.0, "scrollWidth": 32767.0,
        })
        .to_string(),
    ));
    engine.host.script_snapshot(Ok(opaque_white(1000, 700)));

    let reply = engine
        .tool("browser_screenshot", json!({"full_page": true}))
        .await;

    assert!(!reply.is_error, "{:?}", reply.body);
    assert_eq!(engine.host.regions(), vec![SnapshotRegion::Visible]);
    assert_eq!(reply.body["truncated"], true);
}

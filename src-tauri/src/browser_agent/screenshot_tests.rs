use super::host::SnapshotRegion;
use super::screenshot::{
    CssRect, ImageFormat, PNG_LIMIT, argb32_to_rgba, pick_format, plan_output, scale_to,
};

fn element(width: f64, height: f64) -> Option<CssRect> {
    Some(CssRect {
        x: 20.0,
        y: 30.0,
        width,
        height,
    })
}

#[test]
fn a_visible_area_at_ratio_one_keeps_its_size() {
    let plan = plan_output(1000, 700, 1.0, 700.0, false, None);

    assert_eq!(plan.region, SnapshotRegion::Visible);
    assert_eq!((plan.crop.w, plan.crop.h), (1000, 700));
    assert_eq!((plan.out_w, plan.out_h), (1000, 700));
    assert!(!plan.truncated);
}

#[test]
fn screenshot_at_device_pixel_ratio_2() {
    let plan = plan_output(2000, 1400, 2.0, 700.0, false, None);

    assert_eq!((plan.out_w, plan.out_h), (1568, 1098));
    assert!(!plan.truncated);
}

#[test]
fn element_screenshot() {
    let plan = plan_output(1000, 700, 1.0, 700.0, false, element(120.0, 40.0));

    assert_eq!((plan.crop.w, plan.crop.h), (120, 40));
    assert_eq!((plan.out_w, plan.out_h), (120, 40));
}

#[test]
fn element_screenshot_at_device_pixel_ratio_2() {
    let plan = plan_output(2000, 1400, 2.0, 700.0, false, element(120.0, 40.0));

    assert_eq!((plan.crop.w, plan.crop.h), (240, 80));
    assert_eq!((plan.out_w, plan.out_h), (240, 80));
}

#[test]
fn full_page_screenshot_is_cut() {
    let plan = plan_output(1000, 700, 1.0, 12000.0, true, None);

    assert_eq!(plan.region, SnapshotRegion::FullDocument);
    assert_eq!((plan.crop.w, plan.crop.h), (1000, 8000));
    assert!(plan.truncated);
    assert_eq!((plan.out_w, plan.out_h), (196, 1568));
}

#[test]
fn a_full_page_under_the_cut_is_whole() {
    let plan = plan_output(1000, 700, 1.0, 6000.0, true, None);

    assert_eq!(plan.region, SnapshotRegion::FullDocument);
    assert_eq!((plan.crop.w, plan.crop.h), (1000, 6000));
    assert!(!plan.truncated);
    assert_eq!((plan.out_w, plan.out_h), (261, 1568));
}

#[test]
fn very_tall_page_falls_back_to_the_visible_area() {
    let plan = plan_output(1000, 700, 1.0, 40000.0, true, None);

    assert_eq!(plan.region, SnapshotRegion::Visible);
    assert_eq!((plan.crop.w, plan.crop.h), (1000, 700));
    assert!(plan.truncated);
}

#[test]
fn the_height_limit_counts_device_pixels() {
    let plan = plan_output(2000, 1400, 2.0, 9000.0, true, None);

    assert_eq!(plan.region, SnapshotRegion::Visible);
    assert!(plan.truncated);
}

#[test]
fn the_longest_side_is_scaled_to_the_limit() {
    assert_eq!(scale_to(3000, 2000, 1568), (1568, 1045));
    assert_eq!(scale_to(2000, 3000, 1568), (1045, 1568));
    assert_eq!(scale_to(1000, 700, 1568), (1000, 700));
}

#[test]
fn a_png_above_one_and_a_half_mebibytes_becomes_a_jpeg() {
    assert_eq!(pick_format(PNG_LIMIT), ImageFormat::Png);
    assert_eq!(pick_format(PNG_LIMIT + 1), ImageFormat::Jpeg);
}

#[test]
fn premultiplied_argb_converts_to_straight_rgba() {
    let opaque = [10, 20, 30, 255];
    let clear = [9, 9, 9, 0];
    let half = [10, 20, 51, 51];

    let out = argb32_to_rgba(&[opaque, clear, half].concat());

    assert_eq!(out, vec![30, 20, 10, 255, 0, 0, 0, 0, 255, 100, 50, 51]);
}

#[test]
fn large_images_are_scaled_and_recompressed() {
    assert_eq!(scale_to(3000, 2000, 1568), (1568, 1045));
    assert_eq!(pick_format(4 * 1024 * 1024), ImageFormat::Jpeg);
}

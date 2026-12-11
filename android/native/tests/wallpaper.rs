use hydrogen::geometry::{Rect, Size, wallpaper_region_uv};

const EPSILON: f32 = 0.000_001;

fn assert_rect_close(actual: Rect, expected: Rect) {
    for (a, e) in [
        (actual.x, expected.x),
        (actual.y, expected.y),
        (actual.w, expected.w),
        (actual.h, expected.h),
    ] {
        assert!((a - e).abs() < EPSILON, "{actual:?} != {expected:?}");
    }
}

#[test]
fn crops_the_same_wallpaper_region_as_the_surface_zooms_or_moves() {
    let image = Size {
        width: 400,
        height: 200,
    };
    let viewport = Size {
        width: 200,
        height: 200,
    };
    let panel = Rect::new(0.0, 20.0, 200.0, 160.0);
    let crop = |panel, zoom| wallpaper_region_uv(image, viewport, panel, zoom);

    assert_rect_close(crop(panel, 1.0), Rect::new(0.25, 0.1, 0.5, 0.8));
    assert_rect_close(crop(panel, 2.0), Rect::new(0.375, 0.3, 0.25, 0.4));

    // Sub-pixel zoom changes move the crop continuously instead of snapping to whole pixels.
    let start = crop(panel, 1.02);
    let nudged = crop(panel, 1.02001);
    assert_ne!(start, nudged);
    let delta = Rect::new(
        nudged.x - start.x,
        nudged.y - start.y,
        nudged.w - start.w,
        nudged.h - start.h,
    );
    assert!(delta.x.abs() < 0.000_1);
    assert!(delta.y.abs() < 0.000_1);
    assert!(delta.w.abs() < 0.000_1);
    assert!(delta.h.abs() < 0.000_1);
    assert_ne!(start, crop(panel, 1.07));
    assert_ne!(crop(panel, 1.02), crop(Rect { y: 22.0, ..panel }, 1.02));

    // A panel at the wallpaper edge maps past UV 1.0; samplers clamp at the texture edge.
    assert_rect_close(
        crop(Rect::new(180.0, 190.0, 100.0, 20.0), 1.0),
        Rect::new(0.7, 0.95, 0.25, 0.1),
    );
    assert_eq!(
        wallpaper_region_uv(image, Size::default(), panel, 1.0),
        Rect::default()
    );
    assert_eq!(crop(Rect::default(), 1.0), Rect::default());
}

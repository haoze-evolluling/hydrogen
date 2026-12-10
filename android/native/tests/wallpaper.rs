use hydrogen::geometry::{PixelRect, Rect, Size, wallpaper_source_rect};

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
    let crop = |panel, zoom| wallpaper_source_rect(image, viewport, panel, zoom);

    assert_eq!(
        crop(panel, 1.0),
        PixelRect {
            x: 100,
            y: 20,
            w: 200,
            h: 160
        }
    );
    assert_eq!(
        crop(panel, 2.0),
        PixelRect {
            x: 150,
            y: 60,
            w: 100,
            h: 80
        }
    );
    let start = crop(panel, 1.02);
    assert_eq!(start, crop(panel, 1.02001));
    assert_ne!(start, crop(panel, 1.07));
    assert_ne!(start, crop(Rect { y: 22.0, ..panel }, 1.02));

    assert_eq!(
        crop(Rect::new(180.0, 190.0, 100.0, 20.0), 1.0),
        PixelRect {
            x: 280,
            y: 190,
            w: 100,
            h: 10
        }
    );
    assert_eq!(
        wallpaper_source_rect(image, Size::default(), panel, 1.0),
        PixelRect::default()
    );
    assert_eq!(crop(Rect::default(), 1.0), PixelRect::default());
}

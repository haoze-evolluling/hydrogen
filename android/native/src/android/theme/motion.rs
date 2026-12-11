#[derive(Clone, Copy)]
pub struct SpringSpec {
    pub damping: f32,
    pub stiffness: f32,
}

const fn spring(damping: f32, stiffness: f32) -> SpringSpec {
    SpringSpec { damping, stiffness }
}

pub const FOCUS_POSITION: SpringSpec = spring(0.82, 380.0);
pub const FOCUS_SCALE: SpringSpec = spring(0.75, 420.0);
pub const FOCUS_RING: SpringSpec = spring(0.90, 520.0);
pub const DOCK_PRESS: SpringSpec = spring(0.80, 900.0);
pub const CARD_FILL: SpringSpec = spring(0.90, 400.0);
pub const TILE_LIFT: SpringSpec = spring(0.72, 340.0);
pub const TILE_SCALE: SpringSpec = spring(0.70, 420.0);
pub const TILE_RING_IN: SpringSpec = spring(1.0, 700.0);
pub const TILE_RING_OUT: SpringSpec = spring(1.0, 2400.0);
pub const TILE_NUDGE: SpringSpec = spring(0.65, 520.0);
pub const TILE_LEAN: SpringSpec = spring(0.65, 420.0);
pub const GRID_LABEL_DROP: SpringSpec = spring(0.90, 420.0);
pub const GRID_LABEL_ALPHA: SpringSpec = spring(0.90, 400.0);

pub const CONTAINER_MS: i64 = 220;
pub const GREETING_FADE_IN_MS: i64 = 650;
pub const GREETING_FADE_OUT_MS: f32 = 260.0;
pub const GREETING_SLIDE_FRACTION: f32 = 1.0 / 14.0;
pub const DOCK_LABEL_IN_MS: i64 = 180;
pub const DOCK_LABEL_OUT_MS: f32 = 120.0;
pub const DOCK_LABEL_SETTLE_MS: i64 = 200;
pub const DOCK_PRESS_SCALE_X: f32 = 0.0035;
pub const DOCK_PRESS_SCALE_Y: f32 = 0.007;
pub const TOP_FOCUS_SCALE: f32 = 1.06;
pub const QUICK_FOCUS_SCALE: f32 = 1.035;
pub const TILE_FOCUS_SCALE: f32 = 1.075;
pub const TILE_NUDGE_DISTANCE: f32 = 14.0;
pub const TILE_NUDGE_MS: i64 = 90;
pub const TILE_LEAN_DEGREES: f32 = 5.0;
pub const TILE_LEAN_REFERENCE: f32 = 7.0;
pub const TILE_PERSPECTIVE_DISTANCE: f32 = 14.0 * 72.0;
pub const TILE_BACKGROUND_ZOOM: f32 = 0.025;
pub const TILE_GLYPH_SHIFT_DP: f32 = 1.5;
pub const TILE_GLYPH_ZOOM: f32 = 0.10;
pub const TILE_LOGO_LEAN: f32 = 0.035;
pub const TILE_LOGO_SHIFT: f32 = 0.012;
pub const TILE_LOGO_ZOOM: f32 = 0.05;
pub const GRID_LABEL_FOCUS_DROP: f32 = 8.0;
pub const GRID_STAGGER_MS: i64 = 38;
pub const GRID_RISE_MS: i64 = 480;
pub const GRID_FADE_MS: f32 = 420.0;
pub const GRID_RISE_DP: f32 = 16.0;
pub const GRID_SCROLL: f32 = 0.24;
pub const PAGE_SLIDE: f32 = 0.52;
pub const OVERLAY_FADE_IN: f32 = 0.22;
pub const OVERLAY_FADE_OUT: f32 = 0.18;
pub const PICKER_FADE_OUT: f32 = 0.16;
pub const FOCUS_LIGHT_FADE: f32 = 0.18;
pub const HOME_SCRIM_FADE: f32 = 0.52;
pub const DEFAULT_HINT_FADE_IN: f32 = 0.40;
pub const DEFAULT_HINT_FADE_OUT: f32 = 0.20;
pub const AMBIENT_FADE_IN: f32 = 0.90;
pub const AMBIENT_FADE_OUT: f32 = 0.52;
pub const WALLPAPER_ZOOM_CYCLE_MS: f64 = 64000.0;
pub const WALLPAPER_ZOOM: f32 = 1.02;
pub const WALLPAPER_ZOOM_RANGE: f32 = 0.05;
pub const AMBIENT_ZOOM_CYCLE_MS: f64 = 80000.0;
pub const AMBIENT_ZOOM_RANGE: f32 = 0.07;

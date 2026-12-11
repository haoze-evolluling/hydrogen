pub const WHITE: u32 = 0xffffff;
pub const BLACK: u32 = 0x000000;
pub const SCRIM: u32 = 0x02121c;
pub const GLASS_TINT: u32 = 0x06222e;
pub const ACCENT: u32 = 0x6be9d2;
pub const ERROR: u32 = 0xffb4ab;

pub const LIBRARY_TILE: [u32; 2] = [0x3fc1d0, 0x0b3f5c];
pub const SETTINGS_TILE: [u32; 2] = [0xa79bff, 0x4b3fb8];
pub const FALLBACK_TILE: [u32; 2] = [0x2e8fa8, 0x123a52];

// Bitmap artwork takes ARGB; renderer palette entries above are RGB.
pub const ARTWORK_BACKGROUND: u32 = 0xff242426;
pub const ARTWORK_GLOW: [u32; 2] = [0x38ffffff, 0x00ffffff];
pub const ARTWORK_NEUTRAL: [u32; 2] = [0xff6e6e74, 0xff3a3a3c];

pub type AlphaStops<const N: usize> = [(f32, f32); N];

pub const HOME_VERTICAL_SCRIM: AlphaStops<6> = [
    (0.0, 0.30),
    (0.18, 0.06),
    (0.50, 0.0),
    (0.72, 0.30),
    (0.88, 0.58),
    (1.0, 0.74),
];
pub const HOME_HORIZONTAL_SCRIM: AlphaStops<5> = [
    (0.0, 0.50),
    (0.18, 0.36),
    (0.38, 0.10),
    (0.56, 0.0),
    (1.0, 0.06),
];
pub const HOME_FOCUS_SCRIM: f32 = 0.05;
pub const LIBRARY_SCRIM: AlphaStops<4> = [(0.0, 0.34), (0.26, 0.14), (0.70, 0.10), (1.0, 0.42)];
pub const LIBRARY_GLOW_ALPHA: f32 = 0.12;
pub const PICKER_SCRIM: f32 = 0.36;
pub const PICKER_GRADIENT: AlphaStops<3> = [(0.0, 0.40), (0.40, 0.16), (1.0, 0.50)];
pub const AMBIENT_SCRIM: AlphaStops<3> = [(0.0, 0.30), (0.55, 0.30), (1.0, 0.72)];
pub const DARK_CLOCK_ALPHA: f32 = 0.50;

pub const DEFAULT_HINT_FILL: f32 = 0.62;
pub const DEFAULT_HINT_STROKE: f32 = 0.20;
pub const CLOCK_ICON_ALPHA: f32 = 0.96;
pub const SLIDER_RAIL_ALPHA: f32 = 0.85;
pub const SLIDER_KNOB_ALPHA: f32 = 0.92;
pub const QUICK_GLYPH_ALPHA: f32 = 0.92;
pub const QUICK_GLYPH_SECONDARY: f32 = 0.85;

pub const LIST_FILL: f32 = 0.05;
pub const LIST_FOCUS_FILL: f32 = 0.18;
pub const LIST_RING: f32 = 0.12;
pub const LIST_FOCUS_RING: f32 = 0.92;
pub const LIST_SCROLLBAR: f32 = 0.42;
pub const QUICK_FILL: f32 = 0.10;
pub const QUICK_FOCUS_FILL: f32 = 0.22;
pub const STRONG_FOCUS_RING: f32 = 0.95;

pub const STATUS_FILL: f32 = 0.08;
pub const STATUS_STROKE: f32 = 0.10;
pub const STATUS_NEUTRAL_DOT: f32 = 0.45;
pub const STATUS_PROGRESS_TRACK: f32 = 0.14;
pub const GRID_LABEL_IDLE: f32 = 0.88;
pub const PICKER_LABEL_IDLE: f32 = 0.90;
pub const GRID_CARET: f32 = 0.90;

#[derive(Clone, Copy)]
pub struct Shadow {
    pub offset_y_dp: f32,
    pub spread_dp: f32,
    pub alpha: f32,
}

pub const DOCK_SHADOWS: [Shadow; 2] = [
    Shadow {
        offset_y_dp: 0.0,
        spread_dp: 16.0,
        alpha: 0.08,
    },
    Shadow {
        offset_y_dp: 12.0,
        spread_dp: 30.0,
        alpha: 0.16,
    },
];
pub const PANEL_SHADOW: Shadow = Shadow {
    offset_y_dp: 12.0,
    spread_dp: 36.0,
    alpha: 0.20,
};
pub const PANEL_CONTACT_SHADOW_ALPHA: f32 = 0.16;
pub const SHADOW_FALLOFF: [(f32, f32); 4] = [(0.0, 1.0), (0.35, 0.58), (0.70, 0.18), (1.0, 0.0)];

pub const GLASS_RIM_WIDTH_DP: f32 = 1.0;
pub const GLASS_RIM: [(f32, f32); 4] = [(0.0, 0.56), (0.30, 0.24), (0.72, 0.12), (1.0, 0.10)];
pub const GLASS_RIM_PRESS: f32 = 0.18;
pub const TOP_BAR_RING_WIDTH_DP: f32 = 3.0;
pub const LIST_RING_WIDTH_DP: f32 = 2.0;
pub const QUICK_RING_WIDTH_DP: f32 = 3.0;
pub const HINT_RING_WIDTH_DP: f32 = 1.0;
pub const STATUS_RING_WIDTH_DP: f32 = 1.0;

pub const LIBRARY_GLOW_CENTER: [f32; 2] = [0.84, 0.06];
pub const LIBRARY_GLOW_RADIUS: f32 = 0.55;

pub mod glass {
    pub const CHROME_DIM: f32 = 0.30;
    pub const PANEL_DIM: f32 = 0.82;
    pub const PANEL_SCRIM: f32 = 0.40;
    pub const BLUR_RADIUS_DP: f32 = 12.0;
    pub const APPROXIMATE_SAMPLE_DP: f32 = 4.5;
    pub const SATURATION: f32 = 1.5;
    pub const CONTRAST: f32 = 1.0;
    pub const LENS_HEIGHT_DP: f32 = 22.0;
    pub const LENS_AMOUNT_DP: f32 = -16.0;
    pub const LENS_HEIGHT_LIMIT: f32 = 0.30;
    pub const LENS_DISPERSION: f32 = 0.18;
    pub const LENS_CORNER_GRADIENT: f32 = 1.5;

    pub const TINT_GRADIENT: f32 = 0.08;
    pub const TINT_PRESS: f32 = 0.03;
    pub const SHEEN_HEIGHT: f32 = 0.34;
    pub const SHEEN_TOP: f32 = 0.13;
    pub const SHEEN_MIDDLE: f32 = 0.06;
    pub const SHEEN_BOTTOM: f32 = 0.02;
    pub const SHEEN_PRESS: f32 = 0.03;
    pub const FOCUS_Y: f32 = 0.56;
    pub const LIGHT_RADIUS: f32 = 1.2;
    pub const LIGHT_CORE: f32 = 0.55;
    pub const LIGHT_CENTER: f32 = 0.20;
    pub const LIGHT_EDGE: f32 = 0.06;
    pub const LIGHT_PRESS: f32 = 0.10;
    pub const SHADE_START: f32 = 0.68;
    pub const SHADE_ALPHA: f32 = 0.16;
    pub const SHADE_PRESS: f32 = 0.08;
}

pub mod tile {
    pub const SHADOW_BLUR_DP: f32 = 14.0;
    pub const SHADOW_OFFSET_DP: f32 = 10.0;
    pub const SHADOW_ALPHA: f32 = 0.70;
    pub const RESTING_EDGE_WIDTH_DP: f32 = 0.5;
    pub const RESTING_EDGE_ALPHA: f32 = 0.07;
    pub const LIFTED_EDGE_WIDTH_DP: f32 = 1.0;
    pub const LIFTED_EDGE_ALPHA: f32 = 0.24;
    pub const RING_WIDTH_DP: f32 = 2.5;
    pub const RING_GAP_DP: f32 = 4.5;
    pub const RING_GAP_EASE: f32 = 0.60;
    pub const RING_OUTLINE_DP: f32 = 1.0;
    pub const RING_OUTLINE_ALPHA: f32 = 0.32;
    pub const RING_HIGHLIGHTS: [(f32, f32); 3] = [(0.0, 1.0), (0.5, 0.80), (1.0, 0.95)];

    pub const GLYPH_SIZE_RATIO: f32 = 0.30;
    pub const SLIDER_KNOB_ALPHA: f32 = 0.96;
    pub const LIBRARY_CELL_ALPHA: f32 = 0.85;
    pub const LIBRARY_CELL_SIZE: f32 = 0.44;
    pub const LIBRARY_CELL_STRIDE: f32 = 0.56;
    pub const LIBRARY_CELL_RADIUS: f32 = 0.28;
    pub const GLOW_ALPHA: f32 = 0.16;
    pub const GLOW_LIFT: f32 = 0.10;
    pub const TOP_LIGHT_ALPHA: f32 = 0.07;
    pub const TOP_LIGHT_STOP: f32 = 0.30;
    pub const SHADE_ALPHA: f32 = 0.16;
    pub const GLINT_ALPHA: f32 = 0.28;
    pub const GLINT_RADIUS: f32 = 0.75;
    pub const GLINT_ORIGIN_X: f32 = 0.30;
    pub const GLINT_ORIGIN_Y: f32 = -0.25;
    pub const GLINT_LEAN: f32 = 0.25;
    pub const SWEEP_ALPHA: f32 = 0.20;
    pub const SWEEP_SPAN: f32 = 0.85;
    pub const SWEEP_TRAVEL: f32 = 1.75;
}

pub mod artwork {
    // Bump when theme changes affect bitmaps baked to the disk cache.
    pub const CACHE_REVISION: u32 = 1;
    pub const CORNER_RATIO: f32 = 0.225;
    pub const GRADIENT_X: f32 = 0.40;
    pub const GLOW_CENTER_X: f32 = 0.25;
    pub const GLOW_CENTER_Y: f32 = -0.20;
    pub const GLOW_RADIUS: f32 = 0.80;
    pub const LOGO_HEIGHT: f32 = 0.58;
    pub const MAX_LOGO_HEIGHT: f32 = 0.66;
    pub const MAX_LOGO_WIDTH: f32 = 0.62;
    pub const NEUTRAL_SATURATION: f32 = 0.18;
    pub const MIN_SATURATION: f32 = 0.50;
    pub const MAX_SATURATION: f32 = 0.85;
    pub const GRADIENT_LIGHTNESS: [f32; 2] = [0.56, 0.40];
}

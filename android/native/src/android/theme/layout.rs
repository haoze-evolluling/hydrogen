use crate::geometry::Size;

pub const REFERENCE_WIDTH: f32 = 1280.0;
pub const REFERENCE_HEIGHT: f32 = 720.0;
pub const MIN_UI_SCALE: f32 = 0.5;
pub const MAX_UI_SCALE: f32 = 2.5;
pub const TILE_ASPECT: f32 = 0.6; // height / width (5:3)
pub const CONTINUOUS_CORNER: f32 = 0.6;
pub const TILE_RADIUS_RATIO: f32 = 0.21;

pub fn ui_scale(viewport: Size, density: f32) -> f32 {
    // Retain px → dp → design scale for Android's font hinting.
    ((viewport.width as f32 / density) / REFERENCE_WIDTH)
        .min((viewport.height as f32 / density) / REFERENCE_HEIGHT)
        .clamp(MIN_UI_SCALE, MAX_UI_SCALE)
}

pub fn artwork_width(viewport: Size, density: f32) -> i32 {
    const FOCUSED_WIDTH: f32 = 200.0;
    const MIN_WIDTH_PX: i32 = 240;
    const MAX_WIDTH_PX: i32 = 1200;
    ((FOCUSED_WIDTH * ui_scale(viewport, density) * density).round() as i32)
        .clamp(MIN_WIDTH_PX, MAX_WIDTH_PX)
}

pub mod dock {
    pub const TILE_WIDTH: f32 = 128.0;
    pub const TILE_HEIGHT: f32 = TILE_WIDTH * super::TILE_ASPECT;
    pub const TILE_GAP: f32 = 18.0;
    pub const PADDING_X: f32 = 22.0;
    pub const PADDING_Y: f32 = 20.0;
    pub const BOTTOM_DIVISOR: f32 = 6.0;
    pub const BOTTOM_OFFSET: f32 = 58.4;
    pub const MIN_BOTTOM: f32 = 16.0;
    pub const FOCUS_START: f32 = PADDING_X + TILE_WIDTH / 2.0;
    pub const FOCUS_STRIDE: f32 = TILE_WIDTH + TILE_GAP;
    pub const LABEL_BOTTOM_GAP: f32 = 6.0;
    pub const LABEL_LINE_BOX: f32 = 26.0;
}

pub mod greeting {
    pub const START: f32 = 60.0;
    pub const TOP: f32 = 66.0;
    pub const MAX_WIDTH: f32 = 780.0;
    pub const DASH_WIDTH: f32 = 20.0;
    pub const DASH_HEIGHT: f32 = 2.0;
    pub const TAG_GAP: f32 = 10.0;
    pub const TITLE_GAP: f32 = 14.0;
    pub const CONTINUATION_GAP: f32 = 4.0;
    pub const HINT_GAP: f32 = 10.0;
}

pub mod top_bar {
    pub const HEIGHT: f32 = 42.0;
    pub const TOP: f32 = 26.0;
    pub const END: f32 = 56.0;
    pub const GAP: f32 = 14.0;
    pub const CLOCK_PADDING: f32 = 18.0;
    pub const CLOCK_ICON: f32 = 18.0;
    pub const CLOCK_LABEL_GAP: f32 = 10.0;
    pub const SETTINGS_ICON_RATIO: f32 = 0.52;
    pub const CLOCK_OUTLINE_RATIO: f32 = 0.93;
    pub const CLOCK_STROKE_RATIO: f32 = 0.14;
    pub const CLOCK_MINUTE_HAND: f32 = 0.48;
    pub const CLOCK_HOUR_HAND: [f32; 2] = [0.4, 0.1];
    pub const SETTINGS_SLIDERS: [(f32, f32); 3] = [(0.66, 0.24), (0.38, 0.5), (0.58, 0.76)];
    pub const SLIDER_RAIL_INSET: f32 = 0.055;
    pub const SLIDER_RAIL_RADIUS: f32 = 0.045;
    pub const SLIDER_RAIL_CENTER_INSET: f32 = SLIDER_RAIL_INSET + SLIDER_RAIL_RADIUS;
    pub const SLIDER_KNOB_RADIUS: f32 = 0.13;
}

pub mod default_hint {
    pub const TOP: f32 = 30.0;
    pub const HEIGHT: f32 = 32.0;
    pub const DOT: f32 = 6.0;
    pub const PADDING: f32 = 14.0;
    pub const GAP: f32 = 8.0;
}

pub mod ambient {
    pub const PERIOD_GAP: f32 = 6.0;
    pub const DATE_GAP: f32 = 10.0;
    pub const GROUP_BOTTOM_SPACE: f32 = 10.0;
    pub const HINT_BOTTOM: f32 = 42.0;
}

pub mod grid {
    pub const COLUMNS: i32 = 6;
    pub const SIDE_PADDING: f32 = 64.0;
    pub const COLUMN_GAP: f32 = 24.0;
    pub const ROW_TOP: f32 = 24.0;
    pub const SCROLL_END_PADDING: f32 = 80.0;
    pub const ROW_BOTTOM_GAP: f32 = 18.0;
    pub const LABEL_HIT_HEIGHT: f32 = 30.0;
    pub const LABEL_DRAW_MARGIN: f32 = 40.0;
    pub const LABEL_WIDTH_INSET: f32 = 8.0;
    pub const LABEL_TOP: f32 = 12.0;
    pub const CARET_GAP: f32 = 3.0;
    pub const CARET_WIDTH: f32 = 2.0;
    pub const CARET_HEIGHT: f32 = 7.0;
}

pub mod library {
    pub const TITLE_START: f32 = 60.0;
    pub const TITLE_TOP: f32 = 34.0;
    pub const SUBTITLE_GAP: f32 = 8.0;
    pub const GRID_TOP: f32 = 108.0;
    pub const GRID_LABEL_SPACE: f32 = 40.0;
    pub const EMPTY_WIDTH: f32 = 200.0;
    pub const EMPTY_HEIGHT: f32 = 38.0;
}

pub mod picker {
    pub const TITLE_START: f32 = 48.0;
    pub const TITLE_TOP: f32 = 44.0;
    pub const SUBTITLE_GAP: f32 = 10.0;
    pub const GRID_TOP: f32 = 80.0;
    pub const GRID_LABEL_SPACE: f32 = 30.0;
}

pub mod panel {
    pub const RADIUS: f32 = 28.0;
    pub const VIEWPORT_INSET: f32 = 28.0;
    pub const PREFERRED_TOP: f32 = 96.0;
}

pub mod list {
    pub const PADDING: f32 = 24.0;
    pub const TITLE_TOP: f32 = 19.0;
    pub const FOOTER_BOTTOM: f32 = 21.0;
    pub const SECTION_GAP: f32 = 13.0;
    pub const ROW_GAP: f32 = 10.0;
    pub const ROW_PADDING: f32 = 10.0;
    pub const TEXT_INSET: f32 = 16.0;
    pub const TEXT_GAP: f32 = 6.0;
    pub const MIN_ROW_HEIGHT: f32 = 52.0;
    pub const ROW_RADIUS: f32 = 14.0;
}

pub mod options {
    pub const WIDTH: f32 = 510.0;
    pub const WIDTH_WITH_PREVIEW: f32 = 718.0;
    pub const MAX_ROWS: i32 = 7;
    pub const PREVIEW_WIDTH_INSET: f32 = 78.0;
    pub const PREVIEW_WIDTH_RATIO: f32 = 0.55;
    pub const PREVIEW_MAX_WIDTH: f32 = 340.0;
    pub const PREVIEW_GAP: f32 = 18.0;
    pub const PREVIEW_RADIUS: f32 = 16.0;
    pub const SCROLLBAR_INSET: f32 = 10.0;
    pub const SCROLLBAR_WIDTH: f32 = 3.0;
}

pub mod editor {
    pub const WIDTH: f32 = 420.0;
    pub const MAX_TITLE_LINES: i32 = 8;
}

pub mod quick {
    pub const COLUMNS: i32 = 4;
    pub const WIDTH: f32 =
        2.0 * PADDING + COLUMNS as f32 * CARD_WIDTH + (COLUMNS - 1) as f32 * CARD_GAP;
    pub const BODY_HEIGHT: f32 = GRID_BASE_OFFSET + HEADER_SPACE;
    pub const BOTTOM: f32 = 26.0;
    pub const PADDING: f32 = 36.0;
    pub const GRID_BASE_OFFSET: f32 = 2.0 * CARD_HEIGHT + CARD_GAP + GRID_BOTTOM_SPACE;
    const HEADER_SPACE: f32 = 60.0;
    const GRID_BOTTOM_SPACE: f32 = 50.0;
    pub const CARD_WIDTH: f32 = 200.0;
    pub const CARD_HEIGHT: f32 = 108.0;
    pub const CARD_GAP: f32 = 16.0;
    pub const CARD_RADIUS: f32 = 22.0;
    pub const CARD_ICON: f32 = 26.0;
    pub const CARD_TITLE_TOP: f32 = 35.0;
    pub const CARD_TEXT_HEIGHT: f32 = 38.0;
    pub const TIME_TOP: f32 = 30.0;
    pub const DATE_GAP: f32 = 4.0;
    pub const VERSION_GAP: f32 = 3.0;
    pub const HINT_BOTTOM: f32 = 30.0;
}

pub mod status {
    pub const WIDTH: f32 = super::quick::WIDTH - 2.0 * super::quick::PADDING;
    pub const GAP: f32 = 16.0;
    pub const RADIUS: f32 = 14.0;
    pub const TOP: f32 = 11.0;
    pub const INSET: f32 = 16.0;
    pub const DOT: f32 = 6.0;
    pub const DETAIL_INSET: f32 = 32.0;
    const DETAIL_END_INSET: f32 = 10.0;
    pub const DETAIL_WIDTH: f32 = WIDTH - DETAIL_INSET - DETAIL_END_INSET;
    pub const BODY_WIDTH: f32 = WIDTH - 2.0 * INSET;
    pub const MAX_LINES: i32 = 8;
    pub const MESSAGE_GAP: f32 = 5.0;
    pub const PROGRESS_GAP: f32 = 10.0;
    pub const PROGRESS_HEIGHT: f32 = 5.0;
}

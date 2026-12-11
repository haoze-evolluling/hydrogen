use super::color::WHITE;

#[derive(Clone, Copy, PartialEq)]
pub struct TextShadow {
    pub radius_px: f32,
    pub offset_x_px: f32,
    pub offset_y_px: f32,
    pub argb: u32,
}

const NO_SHADOW: TextShadow = TextShadow {
    radius_px: 0.0,
    offset_x_px: 0.0,
    offset_y_px: 0.0,
    argb: 0,
};
const CHROME_SHADOW: TextShadow = TextShadow {
    radius_px: 10.0,
    offset_y_px: 2.0,
    argb: 0x8c000000,
    ..NO_SHADOW
};
const TILE_LABEL_SHADOW: TextShadow = TextShadow {
    radius_px: 12.0,
    offset_y_px: 2.0,
    argb: 0xcc000000,
    ..NO_SHADOW
};
const DISPLAY_SHADOW: TextShadow = TextShadow {
    radius_px: 26.0,
    offset_y_px: 5.0,
    argb: 0x75000000,
    ..NO_SHADOW
};

#[derive(Clone, Copy, PartialEq)]
pub struct TextStyle {
    pub family: Option<&'static str>,
    pub sp: f32,
    pub weight: i32,
    pub tracking: f32,
    pub line_height: f32,
    pub color: u32,
    pub alpha: f32,
    pub shadow: TextShadow,
}

const FONT_FAMILY: Option<&str> = None; // Android's default with system fallback.

const fn text(sp: f32, weight: i32, tracking: f32) -> TextStyle {
    TextStyle {
        family: FONT_FAMILY,
        sp,
        weight,
        tracking,
        line_height: 0.0,
        color: WHITE,
        alpha: 1.0,
        shadow: NO_SHADOW,
    }
}

pub const PANEL_LINE_HEIGHT: f32 = 24.0;
pub const TOP_CLOCK: TextStyle = TextStyle {
    alpha: 0.96,
    shadow: CHROME_SHADOW,
    ..text(15.0, 500, 0.2)
};
pub const DEFAULT_HINT: TextStyle = TextStyle {
    alpha: 0.86,
    ..text(11.0, 400, 0.2)
};
pub const GREETING_TAG: TextStyle = TextStyle {
    alpha: 0.92,
    shadow: CHROME_SHADOW,
    ..text(12.0, 500, 3.2)
};
pub const GREETING_TITLE: TextStyle = TextStyle {
    line_height: 54.0,
    shadow: DISPLAY_SHADOW,
    ..text(46.0, 700, 0.4)
};
pub const GREETING_CONTINUATION: TextStyle = TextStyle {
    line_height: 46.0,
    shadow: DISPLAY_SHADOW,
    ..text(36.0, 700, 0.4)
};
pub const HOME_HINT: TextStyle = TextStyle {
    alpha: 0.84,
    shadow: CHROME_SHADOW,
    ..text(15.0, 400, 0.4)
};
pub const DOCK_LABEL: TextStyle = TextStyle {
    alpha: 0.92,
    shadow: TILE_LABEL_SHADOW,
    ..text(13.0, 500, 0.2)
};

pub const AMBIENT_PERIOD: TextStyle = TextStyle {
    alpha: 0.55,
    ..text(15.0, 500, 4.0)
};
pub const AMBIENT_TIME: TextStyle = TextStyle {
    alpha: 0.95,
    ..text(112.0, 300, 1.0)
};
pub const AMBIENT_DATE: TextStyle = TextStyle {
    alpha: 0.48,
    ..text(16.0, 400, 1.0)
};
pub const AMBIENT_HINT: TextStyle = TextStyle {
    alpha: 0.35,
    ..text(11.0, 400, 0.6)
};

pub const TILE_INITIALS: TextStyle = text(20.0, 600, 0.5);
pub const GRID_LABEL: TextStyle = TextStyle {
    shadow: TILE_LABEL_SHADOW,
    ..text(12.0, 400, 0.0)
};
pub const GRID_LABEL_FOCUSED: TextStyle = TextStyle {
    weight: 500,
    ..GRID_LABEL
};
pub const LIBRARY_TITLE: TextStyle = TextStyle {
    shadow: DISPLAY_SHADOW,
    ..text(38.0, 700, 0.5)
};
pub const LIBRARY_HINT: TextStyle = TextStyle {
    alpha: 0.84,
    shadow: CHROME_SHADOW,
    ..text(12.5, 400, 0.3)
};
pub const LIBRARY_EMPTY: TextStyle = TextStyle {
    alpha: 0.50,
    ..text(16.0, 400, 0.0)
};
pub const PICKER_TITLE: TextStyle = text(34.0, 700, 0.5);
pub const PICKER_HINT: TextStyle = TextStyle {
    alpha: 0.72,
    ..text(12.5, 400, 0.3)
};

pub const PANEL_TITLE: TextStyle = TextStyle {
    alpha: 0.94,
    ..text(19.0, 600, 0.0)
};
pub const PANEL_HINT: TextStyle = TextStyle {
    alpha: 0.62,
    ..text(11.0, 400, 0.0)
};
pub const ACTION_LABEL: TextStyle = TextStyle {
    alpha: 0.94,
    ..text(15.0, 500, 0.0)
};
pub const ACTION_DISABLED: TextStyle = TextStyle {
    alpha: 0.43,
    ..ACTION_LABEL
};
pub const ACTION_DETAIL: TextStyle = TextStyle {
    alpha: 0.67,
    ..text(11.0, 400, 0.0)
};

pub const QUICK_TIME: TextStyle = text(40.0, 700, -0.5);
pub const QUICK_DATE: TextStyle = TextStyle {
    alpha: 0.62,
    ..text(13.0, 400, 0.0)
};
pub const QUICK_BRAND: TextStyle = TextStyle {
    alpha: 0.90,
    ..text(16.0, 600, 0.4)
};
pub const QUICK_VERSION: TextStyle = TextStyle {
    alpha: 0.72,
    ..text(11.0, 400, 0.0)
};
pub const QUICK_CARD_LABEL: TextStyle = TextStyle {
    alpha: 0.90,
    ..text(13.0, 500, 0.0)
};
pub const QUICK_CARD_DETAIL: TextStyle = TextStyle {
    alpha: 0.55,
    ..text(10.0, 400, 0.0)
};

pub const STATUS_MESSAGE: TextStyle = text(11.0, 400, 0.0);
pub const STATUS_NOTE: TextStyle = TextStyle {
    alpha: 0.52,
    ..STATUS_MESSAGE
};
pub const STATUS_DETAIL: TextStyle = TextStyle {
    alpha: 0.82,
    ..text(12.0, 400, 0.0)
};
pub const STATUS_ERROR: TextStyle = TextStyle {
    alpha: 1.0,
    ..STATUS_DETAIL
};

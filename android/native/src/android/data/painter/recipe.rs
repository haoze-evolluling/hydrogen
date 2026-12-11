use crate::pixels::{channel, rgb, round_java};

use crate::android::theme::{color, effects::artwork};

pub type Colors = [u32; 2];

pub const ICON: u8 = 1;
pub const WHITE: u8 = 2;
pub const KEEP_COLORS: u8 = 4;
pub const INTEGRATE: u8 = 8;
pub const VIDAA: u8 = 16;

#[derive(Clone, Copy, Default)]
pub struct Recipe {
    pub flags: u8,
    pub colors: Option<Colors>,
}

impl Recipe {
    pub fn has(self, flag: u8) -> bool {
        self.flags & flag != 0
    }
}

pub fn recipe(package: &str) -> Recipe {
    let (flags, colors) = match package {
        "com.mitv.tvhome" => (WHITE, Some([0xff4c8dff, 0xff1f55e0])),
        "com.duokan.videodaily" => (0, Some([0xffff4b4b, 0xffd0101c])),
        "cn.wps.moffice_i18n_TV" => (WHITE, Some([0xffff5a3c, 0xffd81e1e])),
        "com.dangbeimarket" => (ICON | KEEP_COLORS, None),
        "com.quark.yun.tv" => (WHITE, Some([0xff6a7bff, 0xff3f3be0])),
        "com.lizongying.mytv" => (WHITE, Some([0xff1fa88e, 0xff0e5c55])),
        "com.zmg.ott" => (WHITE, Some([0xff3fa9ff, 0xff1747e0])),
        "com.hispeech.ai.area" => (WHITE, Some([0xff3862ba, 0xff242d99])),
        "com.tcl.tshop" | "com.ucmobile.yun.tv" | "com.sohuott.tv.vod" => (KEEP_COLORS, None),
        "com.wtj.cn.alipantv"
        | "com.baidu.netdisk.tv"
        | "com.dangbei.dbmusic"
        | "com.dangbei.tvlauncher"
        | "com.tencent.karaoketv"
        | "cn.jmake.karaoke.box.open"
        | "com.xunlei.downloadprovider.hd" => (ICON, None),
        "com.jamdeo.tv.vod"
        | "com.android.wechathci"
        | "com.jamdeo.calendar"
        | "com.hisense.multiscreen.screenhelper"
        | "com.hisense.singlelisten"
        | "com.hisense.hitv.hicloud.account"
        | "com.hisense.tv.weather"
        | "com.jamdeo.tv.mediacenter"
        | "com.hisense.vidaaassistant"
        | "com.jamdeo.screensaver"
        | "com.hisense.aiot" => (ICON | INTEGRATE, None),
        "com.android.tv.settings"
        | "com.android.deskclock"
        | "com.android.camera2"
        | "com.android.calendar" => (ICON | INTEGRATE | VIDAA, None),
        _ => return Recipe::default(),
    };
    Recipe { flags, colors }
}

pub fn to_hsl(color: u32) -> [f32; 3] {
    let r = channel(color, 16) as f32 / 255.0;
    let g = channel(color, 8) as f32 / 255.0;
    let b = channel(color, 0) as f32 / 255.0;
    let high = r.max(g).max(b);
    let low = r.min(g).min(b);
    let delta = high - low;
    let lightness = (high + low) / 2.0;
    if delta == 0.0 {
        return [0.0, 0.0, lightness];
    }
    let hue = if high == r {
        ((g - b) / delta) % 6.0
    } else if high == g {
        (b - r) / delta + 2.0
    } else {
        (r - g) / delta + 4.0
    };
    let mut hue = (hue * 60.0) % 360.0;
    if hue < 0.0 {
        hue += 360.0;
    }
    let saturation = delta / (1.0 - (2.0 * lightness - 1.0).abs());
    [hue.clamp(0.0, 360.0), saturation.clamp(0.0, 1.0), lightness]
}

pub fn from_hsl(hue: f32, saturation: f32, lightness: f32) -> u32 {
    let chroma = (1.0 - (2.0 * lightness - 1.0).abs()) * saturation;
    let m = lightness - 0.5 * chroma;
    let x = chroma * (1.0 - ((hue / 60.0) % 2.0 - 1.0).abs());
    let byte = |value| round_java(f64::from(255.0 * (value + m))).clamp(0, 255);
    let (light, mid, dark) = (byte(chroma), byte(x), byte(0.0));
    match hue as i32 / 60 {
        0 => rgb(light, mid, dark),
        1 => rgb(mid, light, dark),
        2 => rgb(dark, light, mid),
        3 => rgb(dark, mid, light),
        4 => rgb(mid, dark, light),
        _ => rgb(light, dark, mid),
    }
}

pub fn from_tint(color: u32) -> Colors {
    let [hue, s, _] = to_hsl(color);
    if s < artwork::NEUTRAL_SATURATION {
        return color::ARTWORK_NEUTRAL;
    }
    let s = s.clamp(artwork::MIN_SATURATION, artwork::MAX_SATURATION);
    artwork::GRADIENT_LIGHTNESS.map(|lightness| from_hsl(hue, s, lightness))
}

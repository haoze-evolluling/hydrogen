use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io;

pub const SCENES: [&str; 3] = ["family", "movies", "games"];
pub const IDLE_CHOICES: [i32; 6] = [30, 60, 75, 180, 300, 0];
pub const MAX_DOCK_SLOTS: usize = 8;
const MAX_RECENT: usize = 1024;
const FORMAT_VERSION: i32 = 1;
const BUILT_IN_WALLPAPERS: [&str; 2] = ["coast", "bing"];
const RETIRED_WALLPAPERS: [&str; 2] = ["earth", "saturn"];

fn default_true() -> bool {
    true
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[repr(i32)]
pub enum BlurMode {
    Approximate = 0,
    Normal = 1,
    #[default]
    Advanced = 2,
}

impl TryFrom<i32> for BlurMode {
    type Error = io::Error;

    fn try_from(value: i32) -> io::Result<Self> {
        match value {
            0 => Ok(Self::Approximate),
            1 => Ok(Self::Normal),
            2 => Ok(Self::Advanced),
            _ => Err(invalid("Invalid blur mode")),
        }
    }
}

fn read_blur_mode<'de, D: serde::Deserializer<'de>>(input: D) -> Result<BlurMode, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum StoredBlur {
        Mode(BlurMode),
        Enabled(bool),
    }

    Ok(match StoredBlur::deserialize(input)? {
        StoredBlur::Mode(mode) => mode,
        StoredBlur::Enabled(true) => BlurMode::Advanced,
        StoredBlur::Enabled(false) => BlurMode::Approximate,
    })
}

/// Settings shared by desktop.json and the backup archive.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DesktopConfig {
    pub version: i32,
    pub wallpaper: String,
    #[serde(default = "default_true")]
    pub bing_auto_update: bool,
    pub idle_seconds: i32,
    pub dark_clock: bool,
    pub hidden: BTreeSet<String>,
    pub recent_first: bool,
    pub scene: String,
    pub docks: BTreeMap<String, Vec<String>>,
    pub covers: BTreeMap<String, String>,
    #[serde(alias = "blur", deserialize_with = "read_blur_mode")]
    pub blur_mode: BlurMode,
}

pub(crate) fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

pub fn is_artwork_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn is_package(package: &str) -> bool {
    package.len() <= 255
        && package.split('.').all(|part| {
            !part.is_empty() && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        })
}

fn valid_slot(slot: &str) -> bool {
    matches!(slot, "library" | "settings") || slot.strip_prefix("app:").is_some_and(is_package)
}

fn valid_dock_layout(scene: &str, slots: &[String]) -> bool {
    if !SCENES.contains(&scene) || !(1..=MAX_DOCK_SLOTS).contains(&slots.len()) {
        return false;
    }

    let mut seen = HashSet::with_capacity(slots.len());
    slots
        .iter()
        .all(|slot| valid_slot(slot) && seen.insert(slot))
}

impl DesktopConfig {
    pub fn decode(json: &str) -> io::Result<Self> {
        let mut config: Self = serde_json::from_str(json)?;
        config.migrate();
        config.validate()?;
        Ok(config)
    }

    /// Retired built-in wallpapers fall back to the default instead of discarding the settings.
    fn migrate(&mut self) {
        if RETIRED_WALLPAPERS.contains(&self.wallpaper.as_str()) {
            self.wallpaper = "coast".into();
        }
    }

    pub fn encode(&self) -> io::Result<String> {
        self.validate()?;
        Ok(serde_json::to_string(self)?)
    }

    fn validate(&self) -> io::Result<()> {
        if self.version != FORMAT_VERSION {
            return Err(invalid("Unsupported desktop settings version"));
        }
        if !BUILT_IN_WALLPAPERS.contains(&self.wallpaper.as_str())
            && !is_artwork_id(&self.wallpaper)
        {
            return Err(invalid("Invalid wallpaper"));
        }
        if !IDLE_CHOICES.contains(&self.idle_seconds) || !SCENES.contains(&self.scene.as_str()) {
            return Err(invalid("Invalid idle timeout or Dock scene"));
        }
        if !self.hidden.iter().all(|v| is_package(v))
            || !self
                .covers
                .iter()
                .all(|(app, id)| is_package(app) && is_artwork_id(id))
        {
            return Err(invalid("Invalid application or artwork identifier"));
        }
        for (scene, slots) in &self.docks {
            if !valid_dock_layout(scene, slots) {
                return Err(invalid("Invalid Dock layout"));
            }
        }
        Ok(())
    }

    pub fn artwork_ids(&self) -> BTreeSet<&str> {
        std::iter::once(self.wallpaper.as_str())
            .chain(self.covers.values().map(String::as_str))
            .filter(|id| is_artwork_id(id))
            .collect()
    }

    pub fn referenced_apps(&self) -> BTreeSet<&str> {
        self.hidden
            .iter()
            .chain(self.covers.keys())
            .map(String::as_str)
            .chain(
                self.docks
                    .values()
                    .flatten()
                    .filter_map(|slot| slot.strip_prefix("app:")),
            )
            .collect()
    }

    pub fn remap_artwork(&mut self, mut map: impl FnMut(&str) -> Option<String>) -> io::Result<()> {
        if let Some(wallpaper) = map(&self.wallpaper) {
            self.wallpaper = wallpaper;
        }
        for id in self.covers.values_mut() {
            *id = map(id).ok_or_else(|| invalid("Missing restored cover"))?;
        }
        self.validate()
    }

    pub fn dock(&self, installed: &[String], fallback: Vec<String>) -> Vec<String> {
        let Some(layout) = self.docks.get(&self.scene) else {
            return fallback;
        };
        let installed: HashSet<_> = installed.iter().map(String::as_str).collect();
        let visible: Vec<_> = layout
            .iter()
            .filter(|slot| {
                slot.strip_prefix("app:")
                    .is_none_or(|package| installed.contains(package))
            })
            .cloned()
            .collect();
        if visible.is_empty() {
            fallback
        } else {
            visible
        }
    }

    pub fn library(&self, apps: &[String], recent: &[String]) -> Vec<usize> {
        let mut visible: Vec<_> = apps
            .iter()
            .enumerate()
            .filter(|(_, package)| !self.hidden.contains(*package))
            .map(|(i, _)| i)
            .collect();
        if self.recent_first {
            let rank: HashMap<_, _> = recent
                .iter()
                .enumerate()
                .map(|(i, package)| (package, i))
                .collect();
            visible.sort_by_key(|&i| rank.get(&apps[i]).copied().unwrap_or(usize::MAX));
        }
        visible
    }
}

impl Default for DesktopConfig {
    fn default() -> Self {
        Self {
            version: FORMAT_VERSION,
            wallpaper: "coast".into(),
            bing_auto_update: true,
            idle_seconds: 75,
            dark_clock: false,
            hidden: BTreeSet::new(),
            recent_first: false,
            scene: "family".into(),
            docks: BTreeMap::new(),
            covers: BTreeMap::new(),
            blur_mode: BlurMode::default(),
        }
    }
}

pub fn record_launch(package: String, recent: Vec<String>) -> Vec<String> {
    let prior = recent
        .into_iter()
        .filter(|name| name != &package)
        .take(MAX_RECENT - 1);
    let mut history = vec![package.clone()];
    history.extend(prior);
    history
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_scenes_and_keeps_uninstalled_packages_in_storage() {
        let json = r#"{"version":1,"wallpaper":"bing","idleSeconds":60,"darkClock":true,
            "hidden":["tv.hidden"],"recentFirst":true,"scene":"movies","docks":{"movies":["app:tv.missing","library"]},
            "covers":{"tv.missing":"0123456789abcdef0123456789abcdef"},"blur":false}"#;
        let config = DesktopConfig::decode(json).unwrap();
        assert!(config.bing_auto_update);
        assert_eq!(config.blur_mode, BlurMode::Approximate);
        assert_eq!(config.dock(&[], vec!["settings".into()]), ["library"]);
        assert_eq!(
            config.referenced_apps(),
            BTreeSet::from(["tv.hidden", "tv.missing"])
        );
        let apps = [
            "tv.first".into(),
            "tv.hidden".into(),
            "tv.latest".into(),
            "tv.last".into(),
        ];
        assert_eq!(
            config.library(&apps, &["tv.latest".into(), "tv.hidden".into()]),
            [2, 0, 3]
        );
        assert_eq!(
            DesktopConfig::decode(&config.encode().unwrap()).unwrap(),
            config
        );
    }

    #[test]
    fn migrates_enabled_blur_and_round_trips_each_mode() {
        let mut config = DesktopConfig::default();
        let old = config
            .encode()
            .unwrap()
            .replace(r#""blurMode":"advanced""#, r#""blur":true"#);
        assert_eq!(
            DesktopConfig::decode(&old).unwrap().blur_mode,
            BlurMode::Advanced
        );
        for mode in [BlurMode::Approximate, BlurMode::Normal, BlurMode::Advanced] {
            config.blur_mode = mode;
            assert_eq!(
                DesktopConfig::decode(&config.encode().unwrap()).unwrap(),
                config
            );
        }
    }

    #[test]
    fn migrates_retired_wallpapers_and_defaults_bing_updates_on() {
        let json = r#"{"version":1,"wallpaper":"saturn","idleSeconds":75,"darkClock":false,
            "hidden":[],"recentFirst":false,"scene":"family","docks":{},"covers":{},
            "blurMode":"advanced"}"#;
        let config = DesktopConfig::decode(json).unwrap();
        assert_eq!(config.wallpaper, "coast");
        assert!(config.bing_auto_update);
    }

    #[test]
    fn rejects_duplicate_slots_and_invalid_artwork_names() {
        let mut config = DesktopConfig::default();
        config
            .docks
            .insert("family".into(), vec!["library".into(), "library".into()]);
        assert!(config.encode().is_err());
        config.docks.clear();
        config.wallpaper = "../../wallpaper.jpg".into();
        assert!(config.encode().is_err());
    }
}
pub mod archive;

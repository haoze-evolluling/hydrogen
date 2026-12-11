use super::{Scene, WHITE};
use crate::android::render::{
    anim::ContainerTransition, batch::Color, glass::WallpaperSample, home::Millis, shader,
};
use crate::geometry::{Rect, Size, wallpaper_region_uv};

pub(super) struct WallpaperTransition {
    texture: u32,
    image: Size,
    zoom: f32,
    clock: ContainerTransition,
    opacity: f32,
}

impl Scene {
    pub(super) fn replace_wallpaper(&mut self, texture: u32, image: Size, crossfade: bool) {
        if let Some(previous) = self.wallpaper_transition.take() {
            shader::delete_textures(&[previous.texture]);
        }
        if crossfade && self.wallpaper != 0 {
            self.wallpaper_transition = Some(WallpaperTransition {
                texture: self.wallpaper,
                image: self.image,
                zoom: self.wallpaper_zoom,
                clock: ContainerTransition::default(),
                opacity: 1.0,
            });
        } else {
            shader::delete_textures(&[self.wallpaper]);
        }
        self.wallpaper = texture;
        self.image = image;
        self.wallpaper_start = -1;
        self.glass.invalidate();
        self.overlay_glass.invalidate();
        self.parent_glass.invalidate();
        for glass in &mut self.top_glass {
            glass.invalidate();
        }
        self.dirty = true;
    }

    pub(super) fn step_wallpaper_transition(&mut self, now: Millis) {
        if let Some(previous) = &mut self.wallpaper_transition {
            previous.opacity = 1.0 - previous.clock.progress(now);
            self.dirty = true;
            if previous.opacity == 0.0 {
                shader::delete_textures(&[previous.texture]);
                self.wallpaper_transition = None;
            }
        }
    }

    pub(super) fn previous_wallpaper(&self, bounds: Rect) -> Option<WallpaperSample> {
        self.wallpaper_transition
            .as_ref()
            .map(|previous| WallpaperSample {
                texture: previous.texture,
                source: wallpaper_region_uv(
                    previous.image,
                    self.layout.viewport,
                    bounds,
                    previous.zoom,
                ),
                opacity: previous.opacity,
            })
    }

    pub(super) fn record_previous_wallpaper(&mut self, screen: Rect) {
        if let Some(previous) = self.previous_wallpaper(screen) {
            self.background.rect_uv(
                screen,
                Color::rgb(WHITE, previous.opacity),
                previous.texture,
                previous.source,
            );
        }
    }
}

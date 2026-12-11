use super::{Scene, on, pages::overlay_shadow};
use crate::android::render::{
    anim::{ContainerTransition, container_bounds, lerp},
    batch::Color,
    chrome::contains,
    home::{Millis, Page},
    panels::{CardSurface, OptionsPanel, SETTINGS_COUNT, draw_panel},
    shader,
    text::TextPainter,
};
use crate::android::theme::{color, effects::glass, layout::panel};
use crate::desktop::BlurMode;
use crate::geometry::{Point, Rect, Size, wallpaper_region_uv};

pub(super) enum DeferredSettingsInput {
    Back,
    Activate(i32, bool),
}

enum PreviousPanel {
    Quick,
    Options(Box<OptionsPanel>),
}

pub(super) struct CardTransition {
    previous: PreviousPanel,
    opening: bool,
    anchor: i32,
    clock: ContainerTransition,
    frame: Option<CardFrame>,
}

struct CardFrame {
    parent: Rect,
    child: Rect,
    card: CardSurface,
    bounds: Rect,
    radius: f32,
    expansion: f32,
}

impl CardTransition {
    fn new(previous: PreviousPanel, opening: bool, anchor: i32) -> Self {
        Self {
            previous,
            opening,
            anchor,
            clock: ContainerTransition::default(),
            frame: None,
        }
    }

    fn parent<'a>(&'a self, live: &'a OptionsPanel) -> Option<&'a OptionsPanel> {
        if self.opening {
            match &self.previous {
                PreviousPanel::Quick => None,
                PreviousPanel::Options(panel) => Some(panel),
            }
        } else if live.settings_depth != 0 {
            Some(live)
        } else {
            None
        }
    }

    fn child<'a>(&'a self, live: &'a OptionsPanel) -> &'a OptionsPanel {
        match &self.previous {
            PreviousPanel::Options(panel) if !self.opening => panel,
            _ => live,
        }
    }
}

fn center(r: Rect) -> Point {
    Point::new(r.x + r.w * 0.5, r.y + r.h * 0.5)
}

impl Scene {
    pub(super) fn settings_opacity(&self) -> f32 {
        if let Some(frame) = self.dock_frame() {
            return frame.expansion;
        }
        if self.shown_overlay == Page::Panel
            || self.shown_overlay == Page::Options && self.options.settings_depth != 0
        {
            self.overlay_alpha.value
        } else {
            0.0
        }
    }

    fn opening_card(&self) -> Option<&CardFrame> {
        self.card_transition
            .as_ref()
            .filter(|motion| motion.opening)?
            .frame
            .as_ref()
    }

    pub(super) fn settings_hit(&self, x: f32, y: f32) -> i32 {
        if let Some(frame) = self.opening_card() {
            if !contains(frame.bounds, x, y) || frame.expansion == 0.0 {
                return -1;
            }
            let offset = center(frame.bounds) - center(frame.child);
            return self.options.hit(x - offset.x, y - offset.y);
        }
        self.options.hit(x, y)
    }

    pub(super) fn touch_overlay_bounds(&self) -> Rect {
        if let Some(frame) = self.dock_frame() {
            frame.bounds
        } else {
            self.opening_card()
                .map_or(self.overlay_bounds, |frame| frame.bounds)
        }
    }

    pub fn load_options(&mut self, panel: OptionsPanel, landing: i32, replace: bool) {
        let mut previous = std::mem::replace(&mut self.options, panel);
        let from = previous.settings_depth;
        let to = self.options.settings_depth;
        self.options
            .select(if landing < 0 { previous.index } else { landing });
        self.options.first = previous.first;

        let page = self.home.page;
        if landing >= 0 && to != 0 {
            if page == Page::Panel && to == 1 {
                self.options.first = 0;
                self.settings_scroll.clear();
                if self.last_page == Page::Panel {
                    self.card_transition = Some(CardTransition::new(
                        PreviousPanel::Quick,
                        true,
                        self.quick.index,
                    ));
                }
            } else if page == Page::Options && from != 0 && from.abs_diff(to) == 1 {
                let opening = to > from;
                let anchor = if opening {
                    self.settings_scroll.resize(from, 0);
                    self.settings_scroll[from - 1] = previous.first;
                    self.options.first = 0;
                    previous.index
                } else {
                    self.options.first = self.settings_scroll.get(to - 1).copied().unwrap_or(0);
                    self.settings_scroll.truncate(to - 1);
                    self.options.index
                };
                // The app menu owns cover textures and routes outside the settings stack.
                if previous.cover == 0 {
                    self.card_transition = Some(CardTransition::new(
                        PreviousPanel::Options(Box::new(std::mem::take(&mut previous))),
                        opening,
                        anchor,
                    ));
                }
            } else if replace && page == Page::Options && from == to && previous.cover == 0 {
                // A screen swapped in place (e.g. the Bing loading row becoming the
                // preview) morphs from the panel it replaces instead of cutting.
                self.options.first = 0;
                let anchor = previous.index.max(0);
                self.card_transition = Some(CardTransition::new(
                    PreviousPanel::Options(Box::new(std::mem::take(&mut previous))),
                    true,
                    anchor,
                ));
            } else if from != to {
                self.settings_scroll.clear();
            }
        }
        shader::delete_textures(&[previous.cover]);
        self.dirty = true;
    }

    pub(super) fn route_settings(&mut self, next: Page, landing: i32) {
        if next == Page::Options {
            return;
        }
        self.card_transition = None;
        self.settings_scroll.clear();
        self.deferred_settings_input = None;
        if self.home.page == Page::Options
            && next == Page::Panel
            && self.options.settings_depth == 1
            && self.options.cover == 0
            && (0..SETTINGS_COUNT).contains(&landing)
        {
            let outgoing = Box::new(std::mem::take(&mut self.options));
            self.card_transition = Some(CardTransition::new(
                PreviousPanel::Options(outgoing),
                false,
                landing,
            ));
        }
    }

    pub(super) fn step_card_transition(
        &mut self,
        t: &mut TextPainter<'_, '_>,
        now: Millis,
        blur_mode: BlurMode,
    ) -> bool {
        let Some(mut motion) = self.card_transition.take() else {
            return true;
        };
        let progress = motion.clock.progress(now);
        self.dirty = true;
        if progress == 1.0 {
            return true;
        }
        let l = &self.layout;
        let anchor = motion.anchor;
        let quick =
            matches!(motion.previous, PreviousPanel::Quick) || self.home.page == Page::Panel;
        let (parent, child, card) = match &mut motion.previous {
            PreviousPanel::Quick => {
                let parent = self.quick.bounds(l, t, &self.clock);
                let child = self.options.bounds(l, t);
                (parent, child, Some(self.quick.card(l, parent, anchor)))
            }
            PreviousPanel::Options(previous) => {
                let from = previous.bounds(l, t);
                if quick {
                    let parent = self.quick.bounds(l, t, &self.clock);
                    (parent, from, Some(self.quick.card(l, parent, anchor)))
                } else {
                    let to = self.options.bounds(l, t);
                    if motion.opening {
                        (from, to, previous.card(l, anchor))
                    } else {
                        (to, from, self.options.card(l, anchor))
                    }
                }
            }
        };
        self.overlay_bounds = if motion.opening { child } else { parent };
        let Some(card) = card else {
            return true;
        };
        let expansion = if motion.opening {
            progress
        } else {
            1.0 - progress
        };
        let bounds = container_bounds(card.bounds, child, expansion);
        let radius = lerp(card.radius, l.px(panel::RADIUS), expansion);
        if expansion < 1.0 {
            let params = self.overlay_glass_params(parent, quick, blur_mode);
            if !self.parent_glass.update(self.wallpaper, params) {
                return false;
            }
        }
        if expansion > 0.0 {
            let mut params = self.overlay_glass_params(bounds, false, blur_mode);
            params.source =
                wallpaper_region_uv(self.image, l.viewport, bounds, self.wallpaper_zoom);
            params.radius = radius;
            // Keep the framebuffer allocation at the child's settled size throughout the move.
            params.buffer = Size {
                width: child.w as i32,
                height: child.h as i32,
            };
            if !self.overlay_glass.update(self.wallpaper, params) {
                return false;
            }
        }
        motion.frame = Some(CardFrame {
            parent,
            child,
            card,
            bounds,
            radius,
            expansion,
        });
        self.card_transition = Some(motion);
        true
    }

    pub(super) fn record_card_transition(&mut self, t: &mut TextPainter<'_, '_>) {
        let Some(motion) = &self.card_transition else {
            return;
        };
        let Some(frame) = &motion.frame else { return };
        let l = &self.layout;
        let b = &mut self.overlay_batch;
        let CardFrame {
            parent,
            child,
            card,
            bounds,
            radius,
            expansion,
        } = *frame;
        let parent_panel = motion.parent(&self.options);
        let child_panel = motion.child(&self.options);
        let back = 1.0 - expansion;
        let parent_scrim =
            glass::PANEL_SCRIM * on(!parent_panel.is_some_and(|p| p.wallpaper_preview));
        let child_scrim = glass::PANEL_SCRIM * on(!child_panel.wallpaper_preview);
        b.fill(
            l.screen(),
            Color::rgb(color::SCRIM, lerp(parent_scrim, child_scrim, expansion)),
        );

        if back > 0.0 {
            let parent_radius = l.px(panel::RADIUS);
            overlay_shadow(b, parent, parent_radius, l.density, back);
            let start = b.mark();
            draw_panel(
                b,
                parent,
                parent_radius,
                l.density,
                self.parent_glass.texture(),
            );
            if let Some(panel) = parent_panel {
                panel.draw(b, t, l, parent, Some(motion.anchor));
            } else {
                self.quick
                    .draw(b, t, l, parent, &self.clock, Some(motion.anchor));
            }
            b.opacity(start, back);
        }

        if expansion > 0.0 {
            overlay_shadow(b, bounds, radius, l.density, expansion);
            let start = b.mark();
            draw_panel(b, bounds, radius, l.density, self.overlay_glass.texture());
            b.opacity(start, expansion);
            let content = &mut self.settings_content;
            child_panel.draw(content, t, l, child, None);
            content.translate(0, center(bounds) - center(child));
        }

        if back > 0.0 {
            card.draw(b, bounds, radius, back);
            let start = b.mark();
            if let Some(panel) = parent_panel {
                panel.draw_card_content(b, t, l, motion.anchor);
            } else {
                self.quick.draw_card_content(b, t, l, parent, motion.anchor);
            }
            b.opacity(start, back);
            b.translate(start, center(bounds) - center(card.bounds));
        }
    }

    pub(super) fn draw_card_transition(&self, viewport: Size) {
        if let Some(frame) = self
            .card_transition
            .as_ref()
            .and_then(|motion| motion.frame.as_ref())
        {
            self.settings_content.draw_clipped(
                viewport,
                frame.bounds,
                frame.radius,
                frame.expansion * self.overlay_alpha.value,
            );
        }
    }
}

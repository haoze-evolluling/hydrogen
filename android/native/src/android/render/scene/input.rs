use super::{DeferredSettingsInput, Scene, TileKind};
use crate::android::render::{
    chrome::contains,
    grid::COLUMNS,
    home::{
        Action, BACK, CANCEL, DOWN, LONG_PRESS, MENU, MOVE, Millis, PRESS, Page, RELEASE, UP,
        center, direction,
    },
    panels::SETTINGS_COUNT,
};

impl Scene {
    pub(super) fn library_visible(&self) -> bool {
        self.home.page == Page::Library || self.home.page == Page::Options && self.options.library
    }

    pub fn resume(&mut self, now: Millis) {
        self.busy = false;
        self.held_key = -1;
        self.touch_index = -2;
        self.home.resume(now);
    }

    pub fn reset(&mut self, now: Millis) -> Action {
        let leaving = self.library_visible();
        self.set_page(Page::Home, self.home.dock_index, now);
        self.home.reset(now);
        self.action_index = self.home.dock_index;
        if leaving {
            Action::ReturnHome
        } else {
            Action::None
        }
    }

    pub fn set_page(&mut self, next: Page, landing: i32, now: Millis) {
        let current = self.home.page;
        self.route_settings(next, landing);
        self.route_dock(next);
        if next == Page::Menu
            && let Some(tile) = self.tiles.get(landing as usize)
        {
            self.editor.slot = landing;
            self.editor.configure(
                self.tiles.len() as i32,
                tile.kind == TileKind::Library,
                &tile.label,
            );
        }
        if next != current {
            if next == Page::Library && current != Page::Options {
                self.library_grid.reset();
            }
            if next == Page::Picker {
                self.picker_grid.reset();
            }
        }
        if next == Page::Panel && (current != Page::Panel || landing >= 0) {
            self.quick.index = landing.clamp(0, SETTINGS_COUNT - 1);
        }
        if next == Page::Options && landing >= 0 {
            self.options.select(landing);
        }
        self.home.set_page(
            next,
            if matches!(next, Page::Home | Page::Menu) {
                landing
            } else {
                -1
            },
            now,
        );
        self.busy = false;
        self.held_key = -1;
        self.touch_index = -2;
        self.dirty = true;
    }

    fn dispatch_home(&mut self, action: Action, now: Millis) -> Action {
        self.action_index = self.home.dock_index;
        let tile = self.tiles.get(self.action_index as usize);
        match (action, tile.map(|tile| tile.kind)) {
            (Action::Library, _) | (Action::Activate, Some(TileKind::Library)) => {
                self.set_page(Page::Library, -1, now)
            }
            (Action::Settings, _) | (Action::Activate, Some(TileKind::Settings)) => {
                self.set_page(Page::Panel, -1, now)
            }
            (Action::Edit, Some(kind)) => {
                let tile = &self.tiles[self.action_index as usize];
                self.editor.slot = self.action_index;
                self.editor.index = 0;
                self.editor.configure(
                    self.tiles.len() as i32,
                    kind == TileKind::Library,
                    &tile.label,
                );
                self.set_page(Page::Menu, -1, now);
            }
            _ => {}
        }
        action
    }

    fn close(&mut self, now: Millis) -> Action {
        if self.card_transition.is_some() {
            self.deferred_settings_input = Some(DeferredSettingsInput::Back);
            return Action::None;
        }
        let page = self.home.page;
        if page == Page::Options {
            self.busy = true;
            return Action::OptionsBack;
        }
        let landing = if matches!(page, Page::Picker | Page::Menu) {
            self.editor.slot
        } else {
            -1
        };
        self.set_page(Page::Home, landing, now);
        self.action_index = self.home.dock_index;
        if page == Page::Library {
            Action::ReturnHome
        } else {
            Action::None
        }
    }

    fn activate_page(&mut self, index: i32, held: bool, now: Millis) -> Action {
        if self.busy || index < 0 {
            return Action::None;
        }
        if self.card_transition.is_some() || self.dock_transition.is_some() {
            self.deferred_settings_input
                .get_or_insert(DeferredSettingsInput::Activate(index, held));
            return Action::None;
        }
        self.dirty = true;
        self.action_index = index;
        let i = index as usize;
        let action = match self.home.page {
            Page::Library if i < self.library_grid.items.len() => {
                self.library_grid.index = index;
                if held {
                    Action::AppInfo
                } else {
                    Action::LaunchApp
                }
            }
            Page::Picker if i < self.picker_grid.items.len() => {
                self.picker_grid.index = index;
                if self.editor.inserting {
                    Action::Insert
                } else {
                    Action::Replace
                }
            }
            Page::Panel if index < SETTINGS_COUNT => {
                self.quick.index = index;
                Action::Quick
            }
            Page::Options if self.options.rows.get(i).is_some_and(|row| row.enabled) => {
                self.options.index = index;
                Action::Option
            }
            Page::Menu if self.editor.enabled.get(i).copied().unwrap_or(false) => {
                self.editor.index = index;
                if index < 2 {
                    self.editor.inserting = index == 1;
                    self.set_page(Page::Picker, -1, now);
                    return Action::None;
                }
                self.action_index = self.editor.slot;
                match index {
                    2 => Action::MoveLeft,
                    3 => Action::MoveRight,
                    _ => Action::Remove,
                }
            }
            _ => return Action::None,
        };
        self.busy = true;
        action
    }

    pub fn key(&mut self, code: i32, action: i32, now: Millis) -> Action {
        if self.home.page == Page::Home {
            let action = self.home.key(code, action, now);
            return self.dispatch_home(action, now);
        }
        if self.busy {
            return Action::None;
        }
        if action == RELEASE {
            if code != self.held_key {
                return Action::None;
            }
            self.held_key = -1;
            return if self.home.page == Page::Options {
                self.activate_page(self.options.index, false, now)
            } else {
                self.activate_page(
                    self.library_grid.index,
                    now - self.held_at >= LONG_PRESS,
                    now,
                )
            };
        }
        if action != PRESS {
            return Action::None;
        }
        if code == BACK {
            return self.close(now);
        }
        self.dirty = true;
        match self.home.page {
            Page::Library => {
                if code == UP && self.library_grid.index < COLUMNS {
                    return self.close(now);
                }
                if code == MENU {
                    return self.activate_page(self.library_grid.index, true, now);
                }
                if center(code) {
                    if self.held_key < 0 {
                        self.held_key = code;
                        self.held_at = now;
                    }
                } else {
                    self.library_grid.direction(code, now, &self.layout);
                }
            }
            Page::Picker => {
                if center(code) {
                    return self.activate_page(self.picker_grid.index, false, now);
                }
                self.picker_grid.direction(code, now, &self.layout);
            }
            Page::Panel => {
                if center(code) {
                    return self.activate_page(self.quick.index, false, now);
                }
                if direction(code) && !self.quick.direction(code, self.layout.rtl) {
                    return self.close(now);
                }
            }
            Page::Menu => {
                if center(code) {
                    return self.activate_page(self.editor.index, false, now);
                }
                if direction(code) {
                    self.editor.direction(code);
                }
            }
            Page::Options => {
                if center(code) && self.held_key < 0 {
                    self.held_key = code;
                }
                if direction(code) {
                    self.options.direction(code);
                }
            }
            Page::Home => {}
        }
        Action::None
    }

    fn hit(&self, x: f32, y: f32) -> i32 {
        let l = &self.layout;
        let p = self.overlay_bounds;
        match self.home.page {
            Page::Library => self.library_grid.hit(x, y, l),
            Page::Picker => self.picker_grid.hit(x, y, l),
            Page::Panel => {
                if let Some(frame) = self.dock_frame() {
                    if !contains(frame.bounds, x, y) {
                        return -1;
                    }
                    self.quick.hit(x - frame.offset.x, y - frame.offset.y, l, p)
                } else {
                    self.quick.hit(x, y, l, p)
                }
            }
            Page::Menu => self.editor.hit(x, y, l, p),
            Page::Options => self.settings_hit(x, y),
            Page::Home => -1,
        }
    }

    pub fn click(&mut self, x: f32, y: f32, held: bool, now: Millis) -> Action {
        if self.home.page == Page::Home {
            let target = self.layout.hit(x, y, self.tiles.len() as i32);
            let action = self.home.click(target, held, now);
            return self.dispatch_home(action, now);
        }
        if self.busy {
            return Action::None;
        }
        let hit = self.hit(x, y);
        if hit < 0
            && matches!(self.home.page, Page::Panel | Page::Menu | Page::Options)
            && !contains(self.touch_overlay_bounds(), x, y)
        {
            return self.close(now);
        }
        self.activate_page(hit, held, now)
    }

    pub fn touch(&mut self, action: i32, x: f32, y: f32, now: Millis) -> Action {
        if self.home.page == Page::Home {
            let target = self.layout.hit(x, y, self.tiles.len() as i32);
            let action = self.home.touch(action, target, now);
            return self.dispatch_home(action, now);
        }
        if self.busy {
            return Action::None;
        }
        let hit = self.hit(x, y);
        match action {
            PRESS => {
                self.touch_index = hit;
                self.touch_y = y;
                self.held_at = now;
                self.dragging = false;
            }
            MOVE if self.touch_index != -2 => {
                let delta = y - self.touch_y;
                let grid = match self.home.page {
                    Page::Library => Some(&mut self.library_grid),
                    Page::Picker => Some(&mut self.picker_grid),
                    _ => None,
                };
                if let Some(grid) = grid
                    && delta.abs() > self.layout.density * 3.0
                {
                    grid.drag(delta, &self.layout);
                } else if self.home.page == Page::Options
                    && self.options.rows.len() as i32 > self.options.shown
                    && delta.abs() > self.layout.px(42.0)
                {
                    self.options.direction(if delta > 0.0 { UP } else { DOWN });
                } else {
                    return Action::None;
                }
                self.touch_y = y;
                self.dragging = true;
                self.dirty = true;
            }
            CANCEL => self.touch_index = -2,
            RELEASE => {
                let activate = !self.dragging && self.touch_index == hit && self.touch_index != -2;
                self.touch_index = -2;
                if activate {
                    return self.click(x, y, now - self.held_at >= LONG_PRESS, now);
                }
            }
            _ => {}
        }
        Action::None
    }

    pub fn tick(&mut self, now: Millis) -> Action {
        if self.card_transition.is_none()
            && self.dock_transition.is_none()
            && let Some(input) = self.deferred_settings_input.take()
        {
            return match input {
                DeferredSettingsInput::Back => self.close(now),
                DeferredSettingsInput::Activate(index, held) => {
                    self.activate_page(index, held, now)
                }
            };
        }
        let action = self.home.tick(now);
        self.dispatch_home(action, now)
    }
}

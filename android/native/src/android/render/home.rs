pub type Millis = i64;

// Android KeyEvent and MotionEvent codes at the JNI boundary.
pub const BACK: i32 = 4;
pub const UP: i32 = 19;
pub const DOWN: i32 = 20;
pub const LEFT: i32 = 21;
pub const RIGHT: i32 = 22;
pub const MENU: i32 = 82;
pub const PRESS: i32 = 0;
pub const RELEASE: i32 = 1;
pub const MOVE: i32 = 2;
pub const CANCEL: i32 = 3;
pub const LONG_PRESS: Millis = 550;

pub fn center(code: i32) -> bool {
    matches!(code, 23 | 66 | 96 | 160)
}
pub fn direction(code: i32) -> bool {
    (UP..=RIGHT).contains(&code)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Row {
    #[default]
    Canvas,
    Dock,
    TopBar,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Home,
    Panel,
    Picker,
    Library,
    Menu,
    Options,
}

impl Page {
    pub fn from_index(index: i32) -> Option<Self> {
        [
            Self::Home,
            Self::Panel,
            Self::Picker,
            Self::Library,
            Self::Menu,
            Self::Options,
        ]
        .get(index as usize)
        .copied()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    None,
    Library,
    Settings,
    Activate,
    Edit,
    ReturnHome,
    LaunchApp,
    AppInfo,
    Quick,
    MoveLeft,
    MoveRight,
    Remove,
    Replace,
    Insert,
    Option,
    OptionsBack,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct Target {
    pub row: Row,
    pub index: i32,
}

impl Target {
    pub const fn new(row: Row, index: i32) -> Self {
        Self { row, index }
    }
}

pub struct Home {
    pub focus: Target,
    pub page: Page,
    pub dock_index: i32,
    pub top_index: i32,
    pub ambient: bool,
    pub locked: bool,
    pub ambient_since: Millis,
    pub nudge_at: Millis,
    pub nudge_direction: i32,
    pub idle_delay: Millis,
    slots: i32,
    key_held: i32,
    wake_key: i32,
    touching: bool,
    opening: bool,
    down_target: Target,
    down_at: Millis,
    active_at: Millis,
}

impl Default for Home {
    fn default() -> Self {
        Self {
            focus: Target::default(),
            page: Page::Home,
            dock_index: 0,
            top_index: 1,
            ambient: false,
            locked: false,
            ambient_since: 0,
            nudge_at: -1000,
            nudge_direction: 0,
            idle_delay: 75000,
            slots: 0,
            key_held: -1,
            wake_key: -1,
            touching: false,
            opening: false,
            down_target: Target::default(),
            down_at: 0,
            active_at: -1,
        }
    }
}

impl Home {
    pub fn pressed(&self) -> bool {
        self.key_held >= 0 && self.focus.row == Row::Dock
    }

    fn select(&mut self, mut target: Target) {
        if target.row == Row::Dock {
            if self.slots == 0 {
                return;
            }
            self.dock_index = target.index.clamp(0, self.slots - 1);
            target.index = self.dock_index;
        }
        if target.row == Row::TopBar {
            self.top_index = target.index;
        }
        self.focus = target;
    }

    fn cancel_press(&mut self) {
        self.touching = false;
        self.key_held = -1;
    }

    pub fn slots(&mut self, count: i32) {
        self.cancel_press();
        self.slots = count;
        self.dock_index = self.dock_index.clamp(0, (count - 1).max(0));
        if self.focus.row != Row::TopBar {
            self.select(if count > 0 {
                Target::new(Row::Dock, self.dock_index)
            } else {
                Target::default()
            });
        }
    }

    fn wake(&mut self, now: Millis) {
        self.ambient = false;
        self.locked = false;
        self.active_at = now;
    }

    pub fn resume(&mut self, now: Millis) {
        self.cancel_press();
        self.wake_key = -1;
        self.opening = false;
        self.active_at = now;
    }

    pub fn set_page(&mut self, next: Page, landing: i32, now: Millis) {
        if landing >= 0 {
            self.select(Target::new(Row::Dock, landing));
        } else if self.page == Page::Library && next == Page::Home {
            self.select(Target::new(Row::Dock, self.dock_index));
        }
        self.page = next;
        self.resume(now);
    }

    pub fn reset(&mut self, now: Millis) {
        self.set_page(Page::Home, self.dock_index, now);
        self.wake(now);
    }

    fn open(&mut self, action: Action) -> Action {
        self.cancel_press();
        self.opening = true;
        action
    }

    fn activate(&mut self, target: Target, held: bool, now: Millis) -> Action {
        if target.row == Row::Canvas {
            return self.open(Action::Library);
        }
        self.select(target);
        if target.row == Row::Dock {
            return self.open(if held { Action::Edit } else { Action::Activate });
        }
        if target.index == 1 {
            return self.open(Action::Settings);
        }
        self.ambient = true;
        self.locked = true;
        self.ambient_since = now;
        Action::None
    }

    pub fn key(&mut self, code: i32, action: i32, now: Millis) -> Action {
        if self.page != Page::Home || self.opening {
            return Action::None;
        }
        self.active_at = now;
        if action == RELEASE {
            if code == self.wake_key {
                self.wake_key = -1;
            }
            if code != self.key_held {
                return Action::None;
            }
            self.key_held = -1;
            return if self.focus == self.down_target {
                self.activate(self.focus, now - self.down_at >= LONG_PRESS, now)
            } else {
                Action::None
            };
        }
        if action != PRESS || code == self.wake_key {
            return Action::None;
        }
        if self.ambient {
            self.wake(now);
            self.wake_key = code;
            self.cancel_press();
            return Action::None;
        }
        if code == MENU {
            return self.open(Action::Settings);
        }
        if code == BACK {
            return Action::None;
        }
        if self.focus.row == Row::Canvas {
            if self.slots > 0 {
                self.select(Target::new(Row::Dock, 0));
            } else if code == UP {
                self.select(Target::new(Row::TopBar, self.top_index));
            }
            return Action::None;
        }
        if center(code) {
            if self.key_held < 0 {
                self.key_held = code;
                self.down_target = self.focus;
                self.down_at = now;
            }
        } else {
            match code {
                LEFT | RIGHT => {
                    let delta = if code == LEFT { -1 } else { 1 };
                    if self.focus.row == Row::TopBar {
                        self.select(Target::new(
                            Row::TopBar,
                            (self.focus.index + delta).clamp(0, 1),
                        ));
                    } else if (0..self.slots).contains(&(self.dock_index + delta)) {
                        self.select(Target::new(Row::Dock, self.dock_index + delta));
                    } else {
                        self.nudge_at = now;
                        self.nudge_direction = delta;
                    }
                }
                UP => self.select(Target::new(Row::TopBar, self.top_index)),
                DOWN => {
                    if self.focus.row == Row::Dock {
                        return self.open(Action::Library);
                    }
                    self.select(Target::new(Row::Dock, self.dock_index));
                }
                _ => {}
            }
        }
        Action::None
    }

    pub fn touch(&mut self, action: i32, target: Target, now: Millis) -> Action {
        if self.page != Page::Home || self.opening {
            return Action::None;
        }
        self.active_at = now;
        if action == PRESS {
            self.cancel_press();
            if self.ambient {
                self.wake(now);
            } else {
                self.touching = true;
                self.down_target = target;
                self.down_at = now;
            }
        } else if action == RELEASE && self.touching {
            self.touching = false;
            if target == self.down_target {
                return self.activate(
                    target,
                    target.row == Row::Dock && now - self.down_at >= LONG_PRESS,
                    now,
                );
            }
        } else if action == CANCEL || target != self.down_target {
            self.touching = false;
        }
        Action::None
    }

    pub fn click(&mut self, target: Target, held: bool, now: Millis) -> Action {
        if self.page != Page::Home || self.opening {
            return Action::None;
        }
        self.active_at = now;
        self.cancel_press();
        if self.ambient {
            self.wake(now);
            return Action::None;
        }
        self.activate(target, held, now)
    }

    pub fn tick(&mut self, now: Millis) -> Action {
        if self.active_at < 0 {
            self.active_at = now;
        }
        if self.page != Page::Home || self.opening || self.ambient {
            return Action::None;
        }
        if self.touching && self.down_target.row == Row::Dock && now - self.down_at >= LONG_PRESS {
            return self.activate(self.down_target, true, now);
        }
        if self.idle_delay > 0
            && !self.touching
            && self.key_held < 0
            && now - self.active_at >= self.idle_delay
        {
            self.ambient = true;
            self.ambient_since = now;
        }
        Action::None
    }
}

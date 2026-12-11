use super::home::Millis;
use crate::android::theme::motion::{CONTAINER_MS, SpringSpec};
use crate::geometry::Rect;

#[derive(Default)]
pub struct ContainerTransition {
    started: Option<Millis>,
}

impl ContainerTransition {
    pub fn progress(&mut self, now: Millis) -> f32 {
        let start = *self.started.get_or_insert(now);
        fast_out_slow_in((now - start) as f32 / CONTAINER_MS as f32)
    }
}

pub fn lerp(from: f32, to: f32, progress: f32) -> f32 {
    from + (to - from) * progress
}

pub fn container_bounds(from: Rect, to: Rect, progress: f32) -> Rect {
    let x = lerp(from.x, to.x, progress);
    let y = lerp(from.y, to.y, progress);
    Rect::new(
        x,
        y,
        lerp(from.right(), to.right(), progress) - x,
        lerp(from.bottom(), to.bottom(), progress) - y,
    )
}

/// Closed form of a unit-mass damped spring, preserving velocity on remote repeats.
#[derive(Clone, Copy, Default)]
pub struct Spring {
    pub value: f32,
    velocity: f32,
}

impl Spring {
    pub const fn at(value: f32) -> Self {
        Self {
            value,
            velocity: 0.0,
        }
    }

    pub fn step(&mut self, target: f32, seconds: f32, spec: SpringSpec) -> bool {
        if self.value == target && self.velocity == 0.0 {
            return false;
        }
        let SpringSpec { damping, stiffness } = spec;
        let w = stiffness.sqrt();
        let a = damping * w;
        let x = self.value - target;
        let decay = (-a * seconds).exp();
        let (c, s) = if damping < 1.0 {
            let b = w * (1.0 - damping * damping).sqrt();
            ((b * seconds).cos(), (b * seconds).sin() / b)
        } else {
            (1.0, seconds)
        };
        self.value = target + decay * (x * c + (self.velocity + a * x) * s);
        self.velocity = decay * (self.velocity * c - (a * self.velocity + stiffness * x) * s);
        if (self.value - target).abs() < 0.0005 && self.velocity.abs() < 0.005 {
            *self = Self::at(target);
        }
        true
    }
}

pub fn fast_out_slow_in(x: f32) -> f32 {
    if x <= 0.0 || x >= 1.0 {
        return x.clamp(0.0, 1.0);
    }
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..12 {
        let t = (lo + hi) * 0.5;
        let s = 1.0 - t;
        if 3.0 * s * s * t * 0.4 + 3.0 * s * t * t * 0.2 + t * t * t < x {
            lo = t;
        } else {
            hi = t;
        }
    }
    let t = (lo + hi) * 0.5;
    t * t * (3.0 - 2.0 * t)
}

#[derive(Default)]
pub struct Tween {
    pub value: f32,
    from: f32,
    to: f32,
    elapsed: f32,
}

impl Tween {
    pub const fn at(value: f32) -> Self {
        Self {
            value,
            from: value,
            to: value,
            elapsed: 0.0,
        }
    }
    pub fn target(&self) -> f32 {
        self.to
    }

    pub fn step(&mut self, target: f32, dt: f32, duration: f32) -> bool {
        if target != self.to {
            self.from = self.value;
            self.to = target;
            self.elapsed = 0.0;
        }
        if self.value == self.to {
            return false;
        }
        self.elapsed += dt;
        self.value = if self.elapsed >= duration {
            self.to
        } else {
            self.from + (self.to - self.from) * fast_out_slow_in(self.elapsed / duration)
        };
        true
    }
}

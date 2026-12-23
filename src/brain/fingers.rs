use super::Brain;
use crate::mode::Mode;

pub(crate) const LEAST_TICKS: u64 = 3;

#[derive(Clone, Copy, Debug, Default)]
struct Held {
    way: f64,
    since: u64,
}

impl Held {
    fn press(&mut self, way: f64, now: u64, is_urgent: bool) -> f64 {
        if way != self.way && (is_urgent || now - self.since >= LEAST_TICKS) {
            *self = Self { way, since: now };
        }
        self.way
    }
}

#[derive(Debug, Default)]
pub(crate) struct Fingers {
    forward: Held,
    side: Held,
}

impl Fingers {
    pub(crate) fn forward(&self) -> f64 {
        self.forward.way
    }
}

impl Brain {
    pub(crate) fn hold_keys(&mut self, forward: f64, side: f64) -> (f64, f64) {
        if self.mode != Mode::Midfight {
            return (forward, side);
        }
        let is_pushed = self.since_hurt() <= 1 && forward > 0.0;
        let forward = self.fingers.forward.press(forward, self.tick, is_pushed);
        (forward, self.fingers.side.press(side, self.tick, false))
    }
}

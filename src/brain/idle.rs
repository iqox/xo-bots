use super::Brain;
use super::space::{flat_between, wrap};
use super::walls::WallPlan;
use crate::mode::Mode;

const IDLE_TICKS: u64 = 100;
const PATIENCE: [u64; 2] = [70, 130];
const FINISH_TICKS: u64 = 60;
const TELEPORTED: f64 = 4.0;
const WAYS: [f64; 7] = [0.0, 45.0, -45.0, 90.0, -90.0, 135.0, -135.0];

#[derive(Clone, Copy, Debug)]
struct Rest {
    from: u64,
    until: u64,
    space: f64,
}

#[derive(Clone, Copy, Debug)]
struct Wait {
    until: u64,
    space: f64,
    is_still: bool,
}

#[derive(Debug, Default)]
pub(crate) struct Idle {
    rival_active_at: u64,
    rival_yaw: f64,
    rival_pitch: f64,
    wait: Option<Wait>,
    rest: Option<Rest>,
    boredom: u64,
    patience: u64,
    finish_until: u64,
    way: f64,
}

impl Brain {
    pub(crate) fn is_peaceful(&self) -> bool {
        self.idle.wait.is_some() || self.idle.rest.is_some()
    }

    pub(crate) fn is_finishing(&self) -> bool {
        self.tick < self.idle.finish_until
    }

    pub(crate) fn note_activity(&mut self) {
        self.idle.rival_active_at = self.tick;
        self.idle.rival_yaw = self.rival.yaw;
        self.idle.rival_pitch = self.rival.pitch;
    }

    pub(crate) fn make_peace_end(&mut self) {
        self.idle.wait = None;
        self.idle.rest = None;
        self.idle.rival_active_at = self.tick;
    }

    pub(crate) fn notice_idleness(&mut self) {
        let moved = flat_between(self.rival.at, self.rival.seen);
        if moved > TELEPORTED {
            self.renew_rival();
        }
        let is_hit = self.since_hurt() <= 1;
        if wrap(self.rival.yaw - self.idle.rival_yaw).abs() > 1.0
            || (self.rival.pitch - self.idle.rival_pitch).abs() > 1.0
            || moved > 3.0
            || moved > 0.03 && self.since_struck() > 25
            || is_hit
        {
            self.note_activity();
        }
        if self.idle.wait.is_some() {
            if is_hit {
                self.idle.wait = None;
                self.idle.rival_active_at = self.tick;
                let ticks = self.dice.between(25, 40);
                self.retreat(ticks, 5.0);
            }
        } else if self.tick - self.idle.rival_active_at >= IDLE_TICKS {
            self.idle.wait = Some(Wait {
                until: self.tick + 120,
                space: 5.0 + self.dice.unit() * 2.0,
                is_still: false,
            });
            self.idle.rest = None;
            self.idle.finish_until = 0;
            self.combo = 0;
            self.calm_down();
        }
    }

    fn calm_down(&mut self) {
        self.landed = 0;
        self.wants_jump = false;
        self.tricks.current = None;
        self.escapes.current = None;
        self.entries.forget();
        self.combos.flow = None;
        self.walls.guard = None;
        self.clicks.forget_plans();
        self.hunt.is_chasing = false;
        self.hunt.fled = 0;
    }

    fn retreat(&mut self, ticks: u64, space: f64) {
        self.idle.rest = Some(Rest {
            from: self.tick,
            until: self.tick + ticks,
            space: space + self.dice.unit() * 1.5,
        });
        self.calm_down();
    }

    fn is_resting(&mut self) -> bool {
        let hurt_at = self.hurt_at;
        self.idle.rest = self.idle.rest.filter(|rest| {
            let is_attacked = hurt_at > Some(rest.from);
            self.tick < rest.until && self.flat <= rest.space && !is_attacked
        });
        self.idle.rest.is_some()
    }

    pub(crate) fn grow_bored(&mut self) {
        if self.is_resting() {
            return;
        }
        let [least, most] = PATIENCE;
        if self.idle.patience == 0 {
            self.idle.patience = self.dice.between(least, most);
        }
        if self.walls.is_pinning {
            self.idle.boredom += 1;
        } else if self.since_hurt() <= 1 {
            self.idle.boredom /= 2;
        } else if self.tick.is_multiple_of(3) {
            self.idle.boredom = self.idle.boredom.saturating_sub(1);
        }
        if self.idle.boredom < self.idle.patience {
            return;
        }
        self.idle.boredom = 0;
        self.idle.patience = self.dice.between(least, most);
        match self.mode {
            Mode::Sumo => {
                let ticks = self.dice.between(40, 60);
                self.retreat(ticks, 5.5);
            }
            Mode::Midfight => {
                self.idle.finish_until = self.tick + FINISH_TICKS;
                let goes_around = self.dice.chance(0.35);
                self.walls.plan = Some(if goes_around {
                    WallPlan::Around
                } else {
                    WallPlan::Finish
                });
            }
        }
    }

    pub(crate) fn stay_away(&mut self) -> Option<(f64, f64)> {
        let Some(mut wait) = self.idle.wait else {
            let space = self.idle.rest?.space;
            return Some(self.back_off(space));
        };
        let is_clear = !self.is_inside(self.at) || self.clearance(self.at) >= 1.8;
        let is_far = self.flat >= wait.space && is_clear;
        wait.is_still |= is_far || self.tick >= wait.until;
        self.idle.wait = Some(wait);
        if wait.is_still {
            return Some((0.0, 0.0));
        }
        Some(self.back_off(wait.space))
    }

    fn back_off(&mut self, space: f64) -> (f64, f64) {
        if self.flat < 0.05 {
            return (-1.0, 0.0);
        }
        let [x, z] = self.towards_rival().map(|axis| -axis);
        let (mut most, mut chosen) = (f64::NEG_INFINITY, 0.0);
        for way in WAYS {
            let (sin, cos) = way.to_radians().sin_cos();
            let goal = [
                self.at[0] + (x * cos - z * sin) * 1.5,
                self.at[1],
                self.at[2] + (x * sin + z * cos) * 1.5,
            ];
            let gap = flat_between(goal, self.rival.at);
            let mut score = gap.min(space) - way.abs() / 900.0;
            if self.is_inside(self.at) {
                score += 1.5 * self.clearance(goal).min(2.5);
            }
            if way == self.idle.way {
                score += 0.15;
            }
            if score > most {
                (most, chosen) = (score, way);
            }
        }
        self.idle.way = chosen;
        let (sin, cos) = (180.0 + chosen).to_radians().sin_cos();
        (cos.round(), -sin.round())
    }
}

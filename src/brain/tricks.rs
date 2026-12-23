use std::f64::consts::PI;

use super::Brain;
use super::combos::Flow;
use super::space::wrap;

const FROM_HITS: u32 = 7;
const MOST_SPACE: f64 = 4.5;
const JUMP_SPACE: f64 = 2.4;
const JUMP_RATE: f64 = 0.25;
const MISTAKE_RATE: f64 = 0.05;
const CHEST: f64 = 1.0;
const EYES: f64 = 1.62;
const MOST_TURN: f64 = 60.0;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum Family {
    #[default]
    Spin,
    Flick,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Trick {
    family: Family,
    pub(crate) start: u64,
    ticks: u64,
    side: f64,
    turn: f64,
    pitch: f64,
    short: f64,
    snap: f64,
}

#[derive(Debug, Default)]
pub(crate) struct Tricks {
    pub(crate) current: Option<Trick>,
    ended_at: Option<u64>,
    side: f64,
    family: Family,
    spree: u64,
    kind: u64,
    done: u32,
    drift: f64,
    sway: f64,
}

impl Brain {
    pub(crate) fn has_begun_trick(&self) -> bool {
        let trick = self.tricks.current;
        trick.is_some_and(|trick| self.tick >= trick.start)
    }

    pub(crate) fn perform(&mut self) {
        self.tricks.current = None;
        let family = match self.combos.flow {
            Some(Flow::Spins | Flow::JumpSpins) => Family::Spin,
            Some(Flow::Flicks) => Family::Flick,
            _ => return,
        };
        let is_ready = self.landed >= FROM_HITS && self.is_rival_high();
        if self.walls.is_rival_near || !is_ready || self.flat > MOST_SPACE {
            return;
        }
        let jumps = self.combos.flow == Some(Flow::JumpSpins);
        let is_over = self.tricks.spree == 0;
        self.tricks.spree = self.tricks.spree.saturating_sub(1);
        if self.tricks.side == 0.0 {
            self.tricks.side = 1.0;
        }
        if jumps {
            self.tricks.side = -self.tricks.side;
            self.tricks.kind = (self.tricks.kind + 1) % 3;
            let flicks = self.tricks.done % 5 == 4;
            self.tricks.family = if flicks { Family::Flick } else { family };
        } else if is_over {
            self.tricks.spree = self.dice.between(2, 6);
            self.tricks.family = family;
            self.tricks.side = self.dice.side();
        } else if self.dice.chance(0.2) {
            self.tricks.side = -self.tricks.side;
        }
        let mut trick = match self.tricks.family {
            Family::Spin => self.spin_trick(jumps),
            Family::Flick => self.flick_trick(),
        };
        if self.flat <= JUMP_SPACE && (jumps || self.dice.chance(JUMP_RATE)) {
            self.wants_jump = true;
        }
        if self.dice.chance(MISTAKE_RATE) {
            trick.ticks += self.dice.between(2, 3);
            trick.short += 30.0;
        }
        self.tricks.current = Some(trick);
        self.tricks.done += 1;
    }

    fn spin_trick(&mut self, jumps: bool) -> Trick {
        let kind = if jumps {
            self.tricks.kind * 18
        } else {
            self.dice.between(0, 99)
        };
        let pitch = match kind {
            0..18 => -45.0,
            18..36 => 40.0,
            _ => 0.0,
        };
        Trick {
            family: Family::Spin,
            start: self.tick + self.dice.between(0, 1),
            ticks: self.dice.between(4, 6),
            side: self.tricks.side,
            turn: 360.0,
            pitch,
            short: 12.0 + self.dice.unit() * 28.0,
            snap: 0.0,
        }
    }

    fn flick_trick(&mut self) -> Trick {
        let wait = self.dice.between(0, 1);
        let (turn, pitch) = match self.dice.between(0, 99) {
            0..40 => (150.0 + self.dice.unit() * 40.0, 0.0),
            40..70 => (70.0 + self.dice.unit() * 50.0, 0.0),
            _ => (10.0 + self.dice.unit() * 30.0, 50.0),
        };
        Trick {
            family: Family::Flick,
            start: self.tick + wait,
            ticks: self.clicks.beat.saturating_sub(wait).max(4),
            side: self.tricks.side,
            turn,
            pitch,
            short: self.dice.unit() * 4.0,
            snap: 1.0 + self.dice.unit(),
        }
    }

    pub(crate) fn turn_head(&mut self) {
        let shake = self.dice.normal();
        let sway = self.dice.normal();
        self.tricks.drift += shake * 0.375 - self.tricks.drift * 0.15;
        self.tricks.sway += sway * 0.05 - self.tricks.sway * 0.1;
        let up = self.rival.at[1] + CHEST + self.tricks.sway - self.at[1] - EYES;
        let aim = -up.atan2(self.flat.max(0.3)).to_degrees();
        if let Some(trick) = self.tricks.current.filter(|trick| self.tick >= trick.start) {
            self.show_trick(trick, aim);
            return;
        }
        let goal = self.look + self.tricks.drift;
        if let Some(angle) = self.running_angle() {
            self.turn_towards(goal + 180.0 + angle, 0.7);
            self.pitch += (5.0 - self.pitch) * 0.4;
            return;
        }
        if self.flat > 0.05 {
            let has_just_ended = self.since(self.tricks.ended_at) <= 4;
            self.turn_towards(goal, if has_just_ended { 0.55 } else { 0.7 });
        }
        let off = aim - self.pitch;
        if off.abs() > 3.0 {
            self.pitch = (self.pitch + off * 0.4).clamp(-89.0, 89.0);
        }
    }

    fn turn_towards(&mut self, yaw: f64, gain: f64) {
        let off = (wrap(yaw - self.yaw) * gain).clamp(-MOST_TURN, MOST_TURN);
        self.yaw = wrap(self.yaw + off);
    }

    fn show_trick(&mut self, trick: Trick, aim: f64) {
        let at = (self.tick - trick.start) as f64;
        let ticks = trick.ticks as f64;
        let part = (at / ticks).min(1.0);
        let (yaw, tilt) = match trick.family {
            Family::Spin => {
                let eased = 0.7 * part + 0.3 * part * part * (3.0 - 2.0 * part);
                ((trick.turn - trick.short) * eased, (PI * part).sin())
            }
            Family::Flick => {
                let out = (at * 0.75).min((ticks - at) * trick.snap).clamp(0.0, 1.0);
                let rest = trick.short * 0.6;
                let yaw = rest + (trick.turn - rest) * out;
                (if at < 1.0 { 0.0 } else { yaw }, out)
            }
        };
        self.yaw = wrap(self.look + trick.side * yaw + self.dice.normal());
        self.pitch = (aim + trick.pitch * tilt).clamp(-89.0, 89.0);
        if part >= 1.0 {
            self.tricks.current = None;
            self.tricks.ended_at = Some(self.tick);
        }
    }
}

use super::Brain;
use super::habits::{BET_TICKS, Choice};
use crate::mode::Mode;

const PIN_ROOM: f64 = 1.5;
const PIN_NEAR: f64 = 2.0;
const PIN_FAR: f64 = 3.5;
const PIN_BACK_TICKS: u64 = 6;
const PIN_SLANT_RATE: f64 = 0.8;
const GUARD_ROOM: f64 = 1.8;
const GUARD_HITS: i32 = 2;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum WallPlan {
    Pin,
    Hold,
    Around,
    Centre,
    Finish,
}

const WALL_PLANS: &[(WallPlan, f64)] = &[
    (WallPlan::Pin, 4.0),
    (WallPlan::Hold, 0.15),
    (WallPlan::Around, 0.8),
    (WallPlan::Centre, 0.15),
];

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum Guard {
    Fight,
    Hug,
    SlipOut,
    Jump,
}

const GUARDS: &[(Guard, f64)] = &[
    (Guard::Fight, 4.0),
    (Guard::Hug, 0.3),
    (Guard::SlipOut, 0.3),
    (Guard::Jump, 0.6),
];

#[derive(Debug, Default)]
pub(crate) struct Walls {
    pub(crate) is_pinning: bool,
    pub(crate) is_cornered: bool,
    pub(crate) is_rival_near: bool,
    pub(crate) plan: Option<WallPlan>,
    pinned_at: Option<u64>,
    pub(crate) guard: Option<Guard>,
    guarded_at: Option<u64>,
    side: f64,
}

impl Brain {
    pub(crate) fn feel_walls(&mut self) {
        self.walls.is_pinning = false;
        self.walls.is_cornered = false;
        self.walls.is_rival_near = false;
        let are_inside = self.is_inside(self.at) && self.is_inside(self.rival.at);
        if !are_inside || self.flat < 0.05 {
            return;
        }
        let [x, z] = self.towards_rival();
        let behind_rival = self.room(self.rival.at, [x, z]);
        let has_combo = self.is_winning() && self.flat < 5.0;
        self.walls.is_pinning = has_combo && behind_rival < PIN_ROOM;
        self.walls.is_cornered = self.room(self.at, [-x, -z]) < 0.4;
        self.walls.is_rival_near = behind_rival < PIN_ROOM + 1.0;
        if self.walls.is_rival_near && self.tricks.current.take().is_some() {
            self.wants_jump = false;
        }
        self.plan_pin();
        self.plan_guard([x, z]);
    }

    fn plan_pin(&mut self) {
        if !self.walls.is_pinning {
            return;
        }
        let is_finishing = self.is_finishing();
        if self.since(self.walls.pinned_at) > 30 && !is_finishing {
            let mut plan = WallPlan::Pin;
            if self.mode == Mode::Midfight {
                let picked = self.pick(WALL_PLANS, [None; 2], Choice::Wall);
                plan = picked.unwrap_or(plan);
                self.bet(Choice::Wall(plan), BET_TICKS);
            }
            self.walls.plan = Some(plan);
        }
        self.walls.pinned_at = Some(self.tick);
        if self.since_struck() == 15 && !is_finishing {
            if let Some(plan) = self.walls.plan {
                self.habits.dislike(Choice::Wall(plan));
            }
            self.walls.plan = Some(WallPlan::Around);
        }
    }

    fn plan_guard(&mut self, [x, z]: [f64; 2]) {
        let is_beaten = self.combo >= GUARD_HITS && self.since_hurt() <= 14;
        if !is_beaten || self.room(self.at, [-x, -z]) >= GUARD_ROOM {
            if self.since(self.walls.guarded_at) > 6 {
                self.walls.guard = None;
            }
            return;
        }
        if self.walls.guard.is_none() {
            let guard = self.pick(GUARDS, [None; 2], Choice::Guard);
            let guard = guard.unwrap_or(Guard::Fight);
            self.bet(Choice::Guard(guard), BET_TICKS);
            self.walls.guard = Some(guard);
            let is_right_freer = self.room(self.at, [-z, x]) > self.room(self.at, [z, -x]);
            self.walls.side = if is_right_freer { -1.0 } else { 1.0 };
        }
        self.walls.guarded_at = Some(self.tick);
    }

    pub(crate) fn hug_wall(&mut self) -> Option<(f64, f64)> {
        match self.walls.guard? {
            Guard::Fight => None,
            Guard::Hug if self.since_hurt() <= 5 => Some((-1.0, 0.0)),
            Guard::Hug => Some((1.0, 0.0)),
            Guard::SlipOut => Some((1.0, self.walls.side)),
            Guard::Jump => {
                self.wants_jump |= self.is_grounded;
                Some((1.0, 0.0))
            }
        }
    }

    pub(crate) fn press(&mut self) -> (f64, f64) {
        let struck = self.since_struck();
        let strafe = self.styles.strafe;
        match self.walls.plan {
            Some(WallPlan::Finish) if self.flat < 1.7 => (0.0, 0.0),
            Some(WallPlan::Finish) => (1.0, 0.0),
            Some(WallPlan::Hold) if self.flat < PIN_FAR => (-1.0, 0.0),
            Some(WallPlan::Hold) => (0.0, 0.0),
            Some(WallPlan::Around) if struck < 4 || self.flat < 2.0 => (-1.0, strafe),
            Some(WallPlan::Around) => (1.0, strafe),
            Some(WallPlan::Centre) if struck < 9 || self.flat < PIN_FAR => (-1.0, 0.0),
            Some(WallPlan::Centre) => (1.0, 0.0),
            Some(WallPlan::Pin) | None => self.pin(struck),
        }
    }

    fn pin(&mut self, struck: u64) -> (f64, f64) {
        if struck == 1 {
            let slants = self.dice.chance(PIN_SLANT_RATE);
            self.styles.slant = if slants { self.dice.side() } else { 0.0 };
        }
        let steps_back = (1..=PIN_BACK_TICKS).contains(&struck);
        let goal = if steps_back { PIN_FAR } else { PIN_NEAR };
        if self.flat < goal {
            (-1.0, self.styles.slant)
        } else {
            (1.0, 0.0)
        }
    }
}

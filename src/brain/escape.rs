use super::Brain;
use super::habits::Choice;
use super::space::{ahead, wrap};
use super::style::Style;
use crate::mode::Mode;

const ESCAPED: f64 = 5.0;
const NEAR: f64 = 2.6;
const FEWEST_HITS: i32 = 5;
const RATE: f64 = 0.35;
const TURN_RATE: f64 = 0.3;
const LEAST_ROOM: f64 = 2.0;
const LEAST_TICKS: u64 = 25;
const MOST_NERVE: f64 = 4.0;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum Flight {
    Run,
    Back,
    Diagonal,
}

const FLIGHTS: &[(Flight, f64)] = &[
    (Flight::Run, 1.0),
    (Flight::Back, 0.8),
    (Flight::Diagonal, 0.8),
];

#[derive(Clone, Copy, Debug)]
pub(crate) struct Escape {
    pub(crate) kind: Flight,
    pub(crate) angle: f64,
    until: u64,
    moment: Choice,
}

#[derive(Debug, Default)]
pub(crate) struct Escapes {
    pub(crate) current: Option<Escape>,
    nerve: f64,
    calm_until: u64,
}

impl Brain {
    pub(crate) fn escape(&mut self) {
        if let Some(escape) = self.escapes.current {
            self.go_on_escaping(escape);
            return;
        }
        let nerve = self.escapes.nerve as i32;
        if self.mode != Mode::Midfight
            || self.combo < FEWEST_HITS + nerve + self.patience()
            || self.tick < self.escapes.calm_until
            || self.since_hurt() != 1
        {
            return;
        }
        let moment = Choice::FlightFrom {
            is_near: self.flat < NEAR,
        };
        let rate = self.habits.chance(moment, RATE);
        if !self.dice.chance(rate) || !self.has_way_back() {
            return;
        }
        let ticks = LEAST_TICKS + self.dice.between(0, 24);
        self.run_away(moment, ticks);
    }

    pub(crate) fn has_way_back(&self) -> bool {
        self.room(self.at, ahead(self.look + 180.0)) >= LEAST_ROOM
    }

    pub(crate) fn run_away(&mut self, moment: Choice, ticks: u64) {
        let kind = self.pick(FLIGHTS, [None; 2], Choice::Flight);
        let kind = kind.unwrap_or(Flight::Run);
        let angles: &[f64] = match kind {
            Flight::Diagonal => &[45.0, -45.0, 65.0, -65.0],
            Flight::Run | Flight::Back => &[0.0, 20.0, -20.0],
        };
        let (mut most, mut angle) = (f64::NEG_INFINITY, 0.0);
        for &way in angles {
            let room = self.room(self.at, ahead(self.look + 180.0 + way));
            let free = room.min(6.0) + self.dice.unit();
            if free > most {
                (most, angle) = (free, way);
            }
        }
        self.escapes.current = Some(Escape {
            kind,
            angle,
            until: self.tick + ticks,
            moment,
        });
        self.tricks.current = None;
    }

    fn go_on_escaping(&mut self, escape: Escape) {
        let kind = Choice::Flight(escape.kind);
        if self.flat > ESCAPED {
            self.habits.learn(kind, true);
            self.habits.learn(escape.moment, true);
            self.escapes.nerve = (self.escapes.nerve - 1.0).max(0.0);
            self.escapes.current = None;
            self.combo = 0;
            self.play(Style::Spacing, 40);
        } else if self.since_struck() <= 1 {
            self.escapes.current = None;
        } else if self.tick >= escape.until || self.since_hurt() == 1 && self.dice.chance(TURN_RATE)
        {
            self.habits.learn(kind, false);
            self.habits.learn(escape.moment, false);
            self.escapes.nerve = (self.escapes.nerve + 1.0).min(MOST_NERVE);
            self.escapes.current = None;
            self.escapes.calm_until = self.tick + self.dice.between(12, 25);
        }
    }

    pub(crate) fn running_angle(&self) -> Option<f64> {
        let escape = self.escapes.current?;
        (escape.kind != Flight::Back).then_some(escape.angle)
    }

    pub(crate) fn hops_away(&self) -> bool {
        let angle = self.running_angle();
        angle.is_some_and(|angle| wrap(self.look + 180.0 + angle - self.yaw).abs() < 30.0)
    }
}

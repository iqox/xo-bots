use super::Brain;
use super::habits::{BET_TICKS, Choice};
use super::space::{Point, ahead, wrap};
use crate::mode::Mode;

const ANSWER_SPACE: f64 = 3.0;
const ANSWER_TICKS: u64 = 9;
const ARRIVAL_SPACE: f64 = 3.2;
const ARRIVAL_TICKS: u64 = 25;
const READS_TO_COPY: u32 = 3;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum Answer {
    Same,
    Back,
    Aside,
    Still,
}

const ANSWERS: &[(Answer, f64)] = &[
    (Answer::Same, 0.5),
    (Answer::Back, 1.0),
    (Answer::Aside, 1.0),
    (Answer::Still, 1.0),
];

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum Arrival {
    Usual,
    Still,
}

const ARRIVALS: &[(Arrival, f64)] = &[(Arrival::Usual, 1.0), (Arrival::Still, 1.5)];

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum Turn {
    None,
    Straight,
    Little,
    Much,
    Copied,
}

const TURNS: &[(Turn, f64)] = &[
    (Turn::None, 2.0),
    (Turn::Straight, 1.4),
    (Turn::Little, 0.25),
    (Turn::Much, 0.1),
    (Turn::Copied, 0.375),
];

#[derive(Clone, Copy, Debug)]
struct Reading {
    from: Point,
    push: [f64; 2],
    launched: Option<u64>,
    turn: f64,
}

#[derive(Debug, Default)]
pub(crate) struct Resets {
    pub(crate) rate: f64,
    reading: Option<Reading>,
    read: u32,
    lateral: f64,
    spread: f64,
    answer: Option<Answer>,
    last_answers: [Option<Answer>; 2],
    arrival: Option<(Arrival, u64)>,
}

impl Brain {
    pub(crate) fn mark_hit(&mut self) {
        self.resets.reading = None;
        self.resets.answer = None;
        if self.mode != Mode::Midfight || self.rival.at[1] > 0.05 {
            return;
        }
        self.resets.reading = Some(Reading {
            from: self.rival.at,
            push: self.towards_rival(),
            launched: None,
            turn: 0.0,
        });
        let rate = self.resets.rate;
        if !self.dice.chance(rate) {
            return;
        }
        let last = self.resets.last_answers;
        let answer = self.pick(ANSWERS, last, Choice::Answer);
        if let Some(answer) = answer {
            self.resets.last_answers = [Some(answer), last[0]];
            self.bet(Choice::Answer(answer), BET_TICKS);
        }
        self.resets.answer = answer;
    }

    pub(crate) fn read_reset(&mut self) {
        let Some(mut reading) = self.resets.reading.take() else {
            return;
        };
        if self.since_struck() > 14 {
            return;
        }
        let [x, z] = reading.push;
        if reading.launched.is_none() && self.rival.at[1] > 0.2 {
            let facing = x.atan2(-z).to_degrees();
            reading.launched = Some(self.tick);
            reading.from = self.rival.seen;
            reading.turn = wrap(self.rival.yaw - facing);
        } else if self.since(reading.launched) == 2 {
            let [from_x, _, from_z] = reading.from;
            let gone = (self.rival.at[0] - from_x) * x + (self.rival.at[2] - from_z) * z;
            let resets = &mut self.resets;
            if gone > 0.36 {
                resets.rate -= resets.rate * 0.2;
                return;
            }
            resets.rate += (1.0 - resets.rate) * 0.25;
            resets.lateral += (reading.turn - resets.lateral) * 0.3;
            resets.spread += (reading.turn.abs() - resets.spread) * 0.3;
            resets.read += 1;
            return;
        }
        self.resets.reading = Some(reading);
    }

    pub(crate) fn jump_reset(&mut self) {
        let is_hit = self.since_hurt() == 1 && self.is_grounded;
        if self.mode != Mode::Midfight || self.escapes.current.is_some() || !is_hit {
            return;
        }
        let can_copy = self.resets.read >= READS_TO_COPY;
        let turns = &TURNS[..TURNS.len() - usize::from(!can_copy)];
        let picked = if self.ruses.wants_reset() {
            Some(Turn::Straight)
        } else {
            self.pick(turns, [None; 2], Choice::Turn)
        };
        let Some(turn) = picked else {
            return;
        };
        self.bet(Choice::Turn(turn), BET_TICKS);
        let side = self.dice.side();
        let angle = match turn {
            Turn::None => return,
            Turn::Straight => 0.0,
            Turn::Little => 10.0 + self.dice.unit() * 12.0,
            Turn::Much => 25.0 + self.dice.unit() * 20.0,
            Turn::Copied => (self.resets.spread + self.dice.normal() * 3.0).min(60.0),
        };
        self.wants_jump = true;
        self.yaw = wrap(self.look + side * angle);
    }

    pub(crate) fn reply(&self) -> Option<(f64, f64)> {
        let answer = self.resets.answer?;
        let is_late = self.since_struck() > ANSWER_TICKS || self.since_hurt() <= 12;
        if is_late || self.flat > ANSWER_SPACE || self.walls.is_cornered {
            return None;
        }
        match answer {
            Answer::Same => None,
            Answer::Back => Some((-1.0, 0.0)),
            Answer::Aside if self.is_trading() => Some((-1.0, 0.0)),
            Answer::Aside if self.resets.lateral > 0.0 => Some((-1.0, -1.0)),
            Answer::Aside => Some((-1.0, 1.0)),
            Answer::Still => Some((0.0, 0.0)),
        }
    }

    pub(crate) fn arrive(&mut self) -> Option<(f64, f64)> {
        let is_neutral = self.since_hurt() > 12 && self.since_struck() > 11;
        if self.mode != Mode::Midfight
            || !is_neutral
            || self.flat > ARRIVAL_SPACE + 0.6
            || self.walls.is_cornered
            || !self.is_grounded
            || self.clicks.passes
        {
            self.resets.arrival = None;
            return None;
        }
        let (arrival, at) = match self.resets.arrival {
            Some(arrival) => arrival,
            None => {
                let mut arrival = Arrival::Usual;
                let rate = self.resets.rate;
                if self.dice.chance(rate) {
                    let picked = self.pick(ARRIVALS, [None; 2], Choice::Arrival);
                    arrival = picked.unwrap_or(arrival);
                    self.bet(Choice::Arrival(arrival), BET_TICKS);
                }
                (arrival, self.tick)
            }
        };
        self.resets.arrival = Some((arrival, at));
        let waits = arrival == Arrival::Still && self.tick - at <= ARRIVAL_TICKS;
        (waits && self.flat <= ARRIVAL_SPACE).then_some((0.0, 0.0))
    }

    pub(crate) fn turned_keys(&self, forward: f64, side: f64) -> (f64, f64) {
        let looks_away = self.ruses.now.is_some_and(|ruse| ruse.turn != 0.0);
        if self.tricks.current.is_none() && !looks_away {
            return (forward, side);
        }
        let [ahead_x, ahead_z] = ahead(self.look);
        let x = side * ahead_z + forward * ahead_x;
        let z = forward * ahead_z - side * ahead_x;
        let [own_x, own_z] = ahead(self.yaw);
        let press = |force: f64| {
            if force.abs() < 0.38 {
                0.0
            } else {
                force.signum()
            }
        };
        (press(z * own_z + x * own_x), press(x * own_z - z * own_x))
    }
}

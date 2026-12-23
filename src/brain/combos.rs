use super::Brain;
use super::habits::Choice;
use crate::mode::Mode;

const FROM_HITS: u32 = 3;
const BET_TICKS: u64 = 20;
const CLOSE: f64 = 2.1;
const TAP_SPACE: f64 = 2.6;
const STRAFE_TICKS: u64 = 3;
const DROP_EVERY: u32 = 4;
const DROP_TO: f64 = 1.4;
const DROP_FROM: f64 = 3.0;
const DROP_SPACE: f64 = 2.8;
const DROP_MOST_TICKS: u64 = 17;
const DROP_ENTER_TICKS: u32 = 5;
const ORBIT_TURN_RATE: f64 = 0.15;
const CIRCLE: [(f64, f64); 4] = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)];

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum Flow {
    Direct,
    Strafe,
    Tap,
    SideTap,
    Orbit,
    Circles,
    LetFall,
    Spins,
    Flicks,
    JumpSpins,
}

const FLOWS: &[(Flow, f64)] = &[
    (Flow::Direct, 1.0),
    (Flow::Strafe, 1.0),
    (Flow::Tap, 1.0),
    (Flow::SideTap, 1.0),
    (Flow::Orbit, 1.0),
    (Flow::Circles, 1.0),
    (Flow::LetFall, 0.8),
];

const SUMO_FLOWS: &[(Flow, f64)] = &[
    (Flow::Direct, 0.5),
    (Flow::Strafe, 1.0),
    (Flow::Tap, 1.0),
    (Flow::SideTap, 1.0),
    (Flow::Orbit, 1.0),
    (Flow::Circles, 1.0),
    (Flow::LetFall, 0.8),
    (Flow::Spins, 1.2),
    (Flow::Flicks, 1.2),
    (Flow::JumpSpins, 1.2),
];

#[derive(Debug, Default)]
pub(crate) struct Combos {
    pub(crate) flow: Option<Flow>,
    last: [Option<Flow>; 2],
    side: f64,
    lets_fall: bool,
    height: f64,
    fall: f64,
    top: f64,
}

impl Brain {
    pub(crate) fn choose_flow(&mut self) {
        if self.landed < FROM_HITS {
            self.combos.flow = None;
            return;
        }
        let current = self.combos.flow.filter(|_| self.landed > FROM_HITS);
        let flow = match current {
            Some(flow) => {
                let turns = match flow {
                    Flow::SideTap | Flow::LetFall => true,
                    Flow::Orbit => self.dice.chance(ORBIT_TURN_RATE),
                    _ => false,
                };
                if turns {
                    self.combos.side = -self.combos.side;
                }
                flow
            }
            None => {
                let flows = match self.mode {
                    Mode::Sumo => SUMO_FLOWS,
                    Mode::Midfight => FLOWS,
                };
                let last = self.combos.last;
                let flow = self.pick(flows, last, Choice::Flow);
                let flow = flow.unwrap_or(Flow::Direct);
                self.combos.last = [Some(flow), last[0]];
                self.combos.side = self.dice.side();
                flow
            }
        };
        self.combos.flow = Some(flow);
        self.combos.lets_fall = flow == Flow::LetFall && self.landed.is_multiple_of(DROP_EVERY);
        self.combos.top = 0.0;
        self.bet(Choice::Flow(flow), BET_TICKS);
    }

    pub(crate) fn flow(&mut self) -> Option<(f64, f64)> {
        let flow = self.combos.flow?;
        if !self.is_winning() || self.tricks.current.is_some() || self.is_sober() {
            return None;
        }
        let struck = self.since_struck();
        let taps = (2..=4).contains(&struck) && self.flat < TAP_SPACE;
        let tap = if taps { -1.0 } else { 1.0 };
        let side = self.combos.side;
        let tap_side = if taps { side } else { 0.0 };
        let (mut forward, mut side) = match flow {
            Flow::Direct | Flow::Spins | Flow::Flicks | Flow::JumpSpins => return None,
            Flow::Strafe if (struck / STRAFE_TICKS).is_multiple_of(2) => (1.0, side),
            Flow::Strafe => (1.0, -side),
            Flow::Tap => (tap, 0.0),
            Flow::SideTap => (tap, tap_side),
            Flow::Orbit => (1.0, side),
            Flow::Circles => self.circle_around(struck, side),
            Flow::LetFall if !self.combos.lets_fall => (tap, tap_side),
            Flow::LetFall if self.awaits_fall() && self.ticks_to_fall() > DROP_ENTER_TICKS => {
                let forward = if self.flat < DROP_SPACE { -1.0 } else { 0.0 };
                return Some((forward, side));
            }
            Flow::LetFall => return Some((1.0, 0.0)),
        };
        if self.flat < CLOSE {
            forward = -1.0;
        }
        if forward < 0.0 && self.walls.is_cornered {
            (forward, side) = (1.0, 0.0);
        }
        Some((forward, side))
    }

    fn circle_around(&self, struck: u64, side: f64) -> (f64, f64) {
        let step = struck.checked_sub(1).filter(|step| *step < 8);
        let is_near = self.flat < TAP_SPACE;
        let step = step.filter(|step| !(2..=5).contains(step) || is_near);
        let keys = step.and_then(|step| CIRCLE.get(usize::try_from(step / 2).ok()?));
        keys.map_or((1.0, 0.0), |(forward, turn)| (*forward, turn * side))
    }

    pub(crate) fn watch_height(&mut self) {
        self.combos.height = self.rival.at[1];
        self.combos.fall = self.rival.at[1] - self.rival.seen[1];
        self.combos.top = self.combos.top.max(self.combos.height);
    }

    pub(crate) fn awaits_fall(&mut self) -> bool {
        self.combos.lets_fall
            && self.is_winning()
            && !self.walls.is_rival_near
            && self.tricks.current.is_none()
            && !self.is_sober()
            && self.combos.top > DROP_FROM
            && self.combos.height > DROP_TO
            && self.since_struck() < DROP_MOST_TICKS
    }

    fn ticks_to_fall(&self) -> u32 {
        let (mut height, mut fall) = (self.combos.height, self.combos.fall);
        for ticks in 0..20 {
            if height <= DROP_TO {
                return ticks;
            }
            fall = (fall - 0.08) * 0.98;
            height += fall;
        }
        20
    }
}

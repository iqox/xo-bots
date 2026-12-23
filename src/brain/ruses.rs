use super::Brain;
use super::habits::{BET_TICKS, Choice};
use super::space::wrap;
use crate::mode::Mode;

const TRADE_TICKS: u64 = 12;
const COMBO_TICKS: u64 = 25;
const FROM_TRADES: u32 = 2;
const RATE: f64 = 0.8;
const QUIET_TICKS: u64 = 60;
const PUSHED_TICKS: u64 = 6;
const STRUCK_TICKS: u64 = 4;
const FARTHEST: f64 = 6.0;
const MOST_TAKEN: i32 = 3;
const ORBIT: f64 = 2.2;
const TOO_CLOSE: f64 = 3.8;
const TURNING_TICKS: u64 = 3;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum Ruse {
    Cut,
    HitSelect,
    Rhythm,
    SideStep,
    DoubleSide,
    FalseEntry,
    OutOfSight,
    HalfCircle,
    Through,
    Miss,
    Freeze,
    JumpReset,
    JumpIn,
    LookAway,
    Restart,
}

const RUSES: &[(Ruse, f64)] = &[
    (Ruse::Cut, 1.2),
    (Ruse::HitSelect, 1.0),
    (Ruse::Rhythm, 1.0),
    (Ruse::SideStep, 1.0),
    (Ruse::DoubleSide, 1.0),
    (Ruse::FalseEntry, 1.0),
    (Ruse::OutOfSight, 1.0),
    (Ruse::HalfCircle, 1.0),
    (Ruse::Through, 0.25),
    (Ruse::Miss, 0.35),
    (Ruse::Freeze, 0.35),
    (Ruse::JumpReset, 0.5),
    (Ruse::JumpIn, 0.4),
    (Ruse::LookAway, 0.25),
    (Ruse::Restart, 0.8),
];

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum Trigger {
    #[default]
    Usual,
    Held,
    Waits,
    Miss,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Move {
    pub(crate) forward: f64,
    pub(crate) side: f64,
    pub(crate) trigger: Trigger,
    pub(crate) turn: f64,
    ticks: u64,
    jumps: bool,
}

impl Move {
    fn keys(forward: f64, side: f64, ticks: u64) -> Self {
        Self {
            forward,
            side,
            ticks,
            ..Self::default()
        }
    }

    fn held(self) -> Self {
        Self {
            trigger: Trigger::Held,
            ..self
        }
    }
}

#[derive(Debug)]
struct Attempt {
    kind: Ruse,
    began: u64,
    moves: Vec<Move>,
}

#[derive(Clone, Copy, Debug)]
struct Blow {
    is_own: bool,
    at: u64,
}

#[derive(Debug, Default)]
pub(crate) struct Ruses {
    pub(crate) now: Option<Move>,
    current: Option<Attempt>,
    last: Option<Ruse>,
    unanswered: Option<Blow>,
    trades: u32,
    is_due: bool,
}

impl Ruses {
    fn forget_trades(&mut self) {
        self.trades = 0;
        self.is_due = false;
    }

    fn is(&self, kind: Ruse) -> bool {
        self.current.as_ref().is_some_and(|ruse| ruse.kind == kind)
    }

    pub(crate) fn wants_reset(&self) -> bool {
        self.is(Ruse::JumpReset)
    }
}

impl Brain {
    pub(crate) fn note_blow(&mut self, is_own: bool) {
        let blow = Blow {
            is_own,
            at: self.tick,
        };
        let Some(before) = self.ruses.unanswered.replace(blow) else {
            return;
        };
        let ticks = self.tick - before.at;
        if before.is_own == is_own {
            if ticks <= COMBO_TICKS {
                self.ruses.forget_trades();
            }
        } else if ticks <= TRADE_TICKS {
            self.ruses.unanswered = None;
            self.ruses.trades += 1;
            let is_stuck = self.mode == Mode::Midfight && self.ruses.trades >= FROM_TRADES;
            self.ruses.is_due = is_stuck && self.dice.chance(RATE);
        }
    }

    pub(crate) fn fool(&mut self) {
        self.ruses.now = None;
        if self.since_hurt().min(self.since_struck()) > QUIET_TICKS {
            self.ruses.forget_trades();
        }
        let is_busy = self.is_peaceful()
            || self.is_winning()
            || self.combo >= MOST_TAKEN
            || self.hunt.is_chasing
            || self.escapes.current.is_some()
            || self.walls.guard.is_some()
            || self.tricks.current.is_some();
        if is_busy {
            self.ruses.is_due = false;
            self.drop_ruse();
            return;
        }
        let is_ready = self.since_hurt() >= PUSHED_TICKS && self.since_struck() >= STRUCK_TICKS;
        if self.ruses.is_due && is_ready && self.flat < FARTHEST {
            self.ruses.is_due = false;
            self.drop_ruse();
            self.start_ruse();
        }
        self.go_on_fooling();
    }

    fn drop_ruse(&mut self) {
        if self.ruses.is(Ruse::Through) {
            self.clicks.passes = false;
        }
        self.ruses.current = None;
    }

    fn start_ruse(&mut self) {
        let may_restart = self.is_behind() && self.has_way_back();
        let ruses = &RUSES[..RUSES.len() - usize::from(!may_restart)];
        let Some(kind) = self.pick(ruses, [self.ruses.last; 2], Choice::Ruse) else {
            return;
        };
        self.ruses.last = Some(kind);
        if kind == Ruse::Restart {
            let ticks = self.dice.between(20, 30);
            self.run_away(Choice::Ruse(kind), ticks);
            return;
        }
        self.bet(Choice::Ruse(kind), BET_TICKS);
        self.clicks.passes = kind == Ruse::Through;
        self.ruses.current = Some(Attempt {
            kind,
            began: self.tick,
            moves: self.moves(kind),
        });
    }

    fn moves(&mut self, kind: Ruse) -> Vec<Move> {
        let away = self.out_of_sight();
        let dice = &mut self.dice;
        let side = dice.side();
        let keys = Move::keys;
        match kind {
            Ruse::Cut => vec![keys(-1.0, 0.0, dice.between(3, 6)), keys(1.0, 0.0, 6)],
            Ruse::HitSelect => {
                let wait = Move {
                    trigger: Trigger::Waits,
                    ..keys(1.0, 0.0, dice.between(4, 7))
                };
                vec![wait]
            }
            Ruse::Rhythm => vec![
                keys(0.0, 0.0, dice.between(0, 6)).held(),
                keys(1.0, 0.0, dice.between(5, 8)),
            ],
            Ruse::SideStep => vec![
                keys(-1.0, side, dice.between(3, 5)),
                keys(1.0, side, dice.between(3, 5)),
            ],
            Ruse::DoubleSide => vec![
                keys(1.0, side, dice.between(3, 5)),
                keys(1.0, -side, dice.between(5, 8)),
            ],
            Ruse::FalseEntry => vec![
                keys(1.0, 0.0, dice.between(2, 4)).held(),
                keys(-1.0, 0.0, dice.between(3, 5)).held(),
                keys(1.0, 0.0, 6),
            ],
            Ruse::OutOfSight => vec![keys(1.0, away, dice.between(8, 12))],
            Ruse::HalfCircle => vec![keys(1.0, side, dice.between(12, 18))],
            Ruse::Through => vec![keys(1.0, 0.0, dice.between(14, 18))],
            Ruse::Miss => {
                let swing = Move {
                    trigger: Trigger::Miss,
                    ..keys(1.0, 0.0, 1)
                };
                vec![
                    keys(-1.0, 0.0, dice.between(1, 2)).held(),
                    swing,
                    keys(-1.0, 0.0, dice.between(2, 4)).held(),
                    keys(1.0, 0.0, 6),
                ]
            }
            Ruse::Freeze => vec![keys(0.0, 0.0, dice.between(4, 7))],
            Ruse::JumpReset => vec![keys(1.0, 0.0, 16)],
            Ruse::JumpIn => {
                let jump = Move {
                    jumps: true,
                    ..keys(1.0, 0.0, 4)
                };
                vec![jump, keys(1.0, 0.0, 9)]
            }
            Ruse::LookAway => {
                let glance = Move {
                    turn: side * (40.0 + dice.unit() * 35.0),
                    ..keys(1.0, 0.0, dice.between(5, 8)).held()
                };
                vec![glance, keys(1.0, 0.0, 5)]
            }
            Ruse::Restart => Vec::new(),
        }
    }

    fn go_on_fooling(&mut self) {
        let Some(ruse) = &self.ruses.current else {
            return;
        };
        let (kind, began) = (ruse.kind, ruse.began);
        let goes_on = matches!(kind, Ruse::Through | Ruse::JumpReset);
        let is_over = self.hurt_at >= Some(began) || !goes_on && self.struck_at >= Some(began);
        let mut at = self.tick - began;
        let next = ruse.moves.iter().find(|next| {
            let is_now = at < next.ticks;
            at = at.saturating_sub(next.ticks);
            is_now
        });
        let Some(mut next) = next.copied().filter(|_| !is_over) else {
            self.drop_ruse();
            return;
        };
        if next.turn != 0.0 && self.flat < TOO_CLOSE {
            self.drop_ruse();
            return;
        }
        if kind == Ruse::HalfCircle && self.flat < ORBIT {
            next.forward = 0.0;
        }
        if next.forward < 0.0 && self.walls.is_cornered {
            next.forward = 1.0;
        }
        if next.turn != 0.0 {
            let turned = (self.tick - began + 1).min(TURNING_TICKS) as f64 / TURNING_TICKS as f64;
            self.yaw = wrap(self.look + next.turn * turned);
        }
        self.wants_jump |= next.jumps && self.is_grounded;
        self.ruses.now = Some(next);
    }
}

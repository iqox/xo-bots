use std::collections::BTreeMap;

use super::Brain;
use super::escape::Flight;
use crate::mode::Mode;

const SUMO_RESET_RATE: f64 = 0.5;
const LONG_COMBO: i32 = 5;
const COMBO_TICKS: u64 = 25;
const PUSHED_TICKS: u64 = 12;
const SLANT_RATE: f64 = 0.5;
const LOOP_RATE: f64 = 0.35;
const LOOP_FROM: u64 = 3;
const CIRCLE: [(f64, f64); 4] = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)];
const FOOLED_TICKS: u64 = 2;

#[derive(Clone, Copy, Debug, Default, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum Style {
    #[default]
    Straight,
    Tap,
    Spacing,
    Strafe,
    HitSelect,
}

const STYLES: [(Style, f64); 5] = [
    (Style::Tap, 3.0),
    (Style::Spacing, 3.0),
    (Style::Straight, 1.0),
    (Style::Strafe, 1.0),
    (Style::HitSelect, 1.0),
];

#[derive(Clone, Copy, Debug)]
pub(crate) struct Plan {
    space: f64,
    gap: f64,
    tap: u64,
    delay: u64,
    trade: u64,
    strafe: f64,
    pub(crate) hold: u64,
}

impl Style {
    pub(crate) const fn plan(self) -> Plan {
        let usual = Plan {
            space: 2.2,
            gap: 0.0,
            tap: 2,
            delay: 4,
            trade: 2,
            strafe: 0.0,
            hold: 0,
        };
        match self {
            Self::Straight => Plan {
                space: 1.8,
                tap: 0,
                ..usual
            },
            Self::Tap => usual,
            Self::Spacing => Plan {
                space: 2.5,
                gap: 2.0,
                delay: 2,
                ..usual
            },
            Self::Strafe => Plan {
                strafe: 0.4,
                ..usual
            },
            Self::HitSelect => Plan { hold: 6, ..usual },
        }
    }
}

#[derive(Debug, Default)]
pub(crate) struct Styles {
    pub(crate) current: Style,
    pub(crate) strafe: f64,
    pub(crate) slant: f64,
    pub(crate) is_backing: bool,
    until: u64,
    scores: BTreeMap<Style, f64>,
    strafe_until: u64,
    circle_until: u64,
    circles: bool,
    looped: Option<u64>,
    loop_side: f64,
}

impl Styles {
    pub(crate) fn score(&mut self, points: f64) {
        *self.scores.entry(self.current).or_default() += points;
    }

    pub(crate) fn change_soon(&mut self) {
        self.until = 0;
    }
}

impl Brain {
    pub(crate) fn play(&mut self, style: Style, ticks: u64) {
        self.styles.current = style;
        self.styles.until = self.tick + ticks;
    }

    fn pick_style(&mut self) {
        if self.tick < self.styles.until {
            return;
        }
        let score = |style| self.styles.scores.get(&style).copied().unwrap_or_default();
        let weights = STYLES.map(|(style, prior)| {
            let learned = (score(style) * 0.2).clamp(-1.5, 1.5);
            (style, prior * learned.exp())
        });
        let mut at = self.dice.unit() * weights.iter().map(|(_, weight)| weight).sum::<f64>();
        let mut chosen = Style::Tap;
        for (style, weight) in weights {
            chosen = style;
            at -= weight;
            if at <= 0.0 {
                break;
            }
        }
        for score in self.styles.scores.values_mut() {
            *score *= 0.9;
        }
        let ticks = self.dice.between(25, 74);
        self.play(chosen, ticks);
    }

    fn sway_keys(&mut self, strafe: f64) {
        if self.tick >= self.styles.strafe_until {
            self.styles.strafe_until = self.tick + self.dice.between(20, 49);
            self.styles.strafe = self.dice.side();
        }
        if self.tick >= self.styles.circle_until {
            self.styles.circle_until = self.tick + self.dice.between(12, 25);
            self.styles.circles = self.dice.chance(strafe);
        }
    }

    pub(crate) fn walk(&mut self) -> (f64, f64) {
        self.pick_style();
        let plan = self.styles.current.plan();
        if self.since_hurt() > COMBO_TICKS {
            self.combo = 0;
        }
        let was_hit_on_ground = self.since_hurt() == 1 && self.is_grounded;
        if self.mode == Mode::Sumo && was_hit_on_ground && self.dice.chance(SUMO_RESET_RATE) {
            self.wants_jump = true;
        }
        if let Some(escape) = self.escapes.current {
            let is_back = escape.kind == Flight::Back;
            return (if is_back { -1.0 } else { 1.0 }, 0.0);
        }
        if let Some(keys) = self.hug_wall() {
            return keys;
        }
        if self.combo >= LONG_COMBO {
            return (1.0, 0.0);
        }
        if let Some(ruse) = self.ruses.now {
            return (ruse.forward, ruse.side);
        }
        self.sway_keys(plan.strafe);
        let (mut side, mut tap) = (0.0, plan.tap);
        if self.is_trading() {
            tap = plan.trade;
        } else if self.flat < 6.0 && self.styles.circles {
            side = self.styles.strafe;
        }
        if self.since_hurt() <= PUSHED_TICKS {
            return (1.0, side);
        }
        if self.brakes() {
            return (-1.0, 0.0);
        }
        if self.tick < self.clicks.through_until || self.hunt.is_chasing {
            return (1.0, 0.0);
        }
        if let Some(keys) = self.arrive().or_else(|| self.reply()) {
            return keys;
        }
        if self.walls.is_pinning && self.tricks.current.is_none() {
            return self.press();
        }
        if let Some(keys) = self.space_out() {
            return keys;
        }
        if let Some(keys) = self.enter() {
            return keys;
        }
        if let Some(keys) = self.flow().or_else(|| self.circle()) {
            self.styles.is_backing = keys.0 < 0.0;
            return keys;
        }
        self.keep_space(plan, tap, side)
    }

    fn circle(&mut self) -> Option<(f64, f64)> {
        if !self.is_winning() {
            return None;
        }
        let has_trick = self.tricks.current.is_some();
        if self.styles.looped != self.struck_at {
            self.styles.looped = self.struck_at;
            let starts = !has_trick && self.landed >= 2 && self.dice.chance(LOOP_RATE);
            self.styles.loop_side = if starts { self.dice.side() } else { 0.0 };
        }
        if self.styles.loop_side == 0.0 || has_trick {
            return None;
        }
        let step = self.since_struck().checked_sub(LOOP_FROM)?;
        let (forward, side) = CIRCLE.get(usize::try_from(step).ok()?)?;
        Some((*forward, side * self.styles.loop_side))
    }

    fn keep_space(&mut self, plan: Plan, tap: u64, mut side: f64) -> (f64, f64) {
        let struck = self.since_struck();
        let is_winning = self.is_winning();
        let space = if is_winning { plan.space } else { plan.gap };
        let is_tapping = struck > plan.delay && struck <= plan.delay + tap;
        let mut forward = 1.0;
        if self.since(self.clicks.fooled_at) <= FOOLED_TICKS || self.flat < space || is_tapping {
            forward = -1.0;
            if !self.styles.is_backing {
                let slants = self.dice.chance(SLANT_RATE);
                self.styles.slant = if slants { self.dice.side() } else { 0.0 };
            }
            if is_winning && self.styles.slant != 0.0 {
                side = self.styles.slant;
            }
        }
        if forward < 0.0 && self.walls.is_cornered {
            (forward, side) = (1.0, 0.0);
        }
        self.styles.is_backing = forward < 0.0;
        (forward, side)
    }
}

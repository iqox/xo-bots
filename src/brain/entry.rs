use super::Brain;
use super::habits::Choice;

const FEINT_RATE: f64 = 0.4;
const FAR: f64 = 9.0;
const CLOSE: f64 = 3.1;
const IDLE_TICKS: u64 = 12;
const AGAIN_TICKS: u64 = 30;
const JUDGED_TICKS: u64 = 40;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum Entry {
    Straight,
    Brake,
    ZigZag,
    Side,
    Feint,
    DoubleBrake,
    Around,
    Retreat,
    Swerve,
    FakeJump,
    PauseAndSide,
    OutOfSight,
    SightBait,
    CrossSight,
}

const ENTRIES: &[(Entry, f64)] = &[
    (Entry::Straight, 1.6),
    (Entry::Brake, 0.9),
    (Entry::ZigZag, 1.4),
    (Entry::Side, 0.9),
    (Entry::Feint, 0.6),
    (Entry::DoubleBrake, 0.8),
    (Entry::Around, 1.0),
    (Entry::Retreat, 0.7),
    (Entry::Swerve, 1.0),
    (Entry::FakeJump, 0.6),
    (Entry::PauseAndSide, 0.8),
    (Entry::OutOfSight, 1.2),
    (Entry::SightBait, 1.0),
    (Entry::CrossSight, 0.4),
];

#[derive(Clone, Copy, Debug, Default)]
struct Step {
    ticks: u64,
    forward: f64,
    side: f64,
    sight: f64,
    jumps: bool,
}

#[derive(Debug, Default)]
struct Approach {
    kind: Option<Entry>,
    from: f64,
    began: Option<u64>,
    steps: Vec<Step>,
    sight: f64,
}

#[derive(Debug, Default)]
pub(crate) struct Entries {
    current: Option<Approach>,
    last: [Option<Entry>; 2],
    judged: Option<(Entry, u64)>,
}

impl Entries {
    pub(crate) fn forget(&mut self) {
        self.current = None;
    }
}

impl Brain {
    fn script(&mut self, kind: Entry) -> (f64, Vec<Step>) {
        let dice = &mut self.dice;
        let mut side = dice.side();
        let near = 3.9 + dice.unit() * 1.1;
        let still = |ticks| Step {
            ticks,
            ..Step::default()
        };
        let walk = |forward, side, ticks| Step {
            forward,
            side,
            ticks,
            ..Step::default()
        };
        let sight = |forward, sight, ticks| Step {
            forward,
            sight,
            ticks,
            ..Step::default()
        };
        match kind {
            Entry::Straight => (5.0, Vec::new()),
            Entry::Brake => (near, vec![still(dice.between(4, 8))]),
            Entry::ZigZag => {
                let mut steps = Vec::new();
                for _ in 0..dice.between(3, 5) {
                    steps.push(walk(1.0, side, dice.between(3, 5)));
                    side = -side;
                }
                (6.0, steps)
            }
            Entry::Side => (4.8, vec![walk(0.0, side, dice.between(5, 8))]),
            Entry::Feint => (near - 0.2, vec![walk(-1.0, 0.0, dice.between(3, 5))]),
            Entry::DoubleBrake => {
                let first = still(dice.between(3, 5));
                let second = walk(1.0, 0.0, dice.between(3, 4));
                (near + 1.2, vec![first, second, still(dice.between(3, 5))])
            }
            Entry::Around => {
                let first = walk(1.0, side, dice.between(5, 8));
                (near + 1.0, vec![first, walk(0.0, side, dice.between(4, 7))])
            }
            Entry::Retreat => (near + 0.3, vec![walk(-1.0, side, dice.between(5, 9))]),
            Entry::Swerve => {
                let first = walk(1.0, side, dice.between(4, 6));
                let second = walk(0.0, -side, dice.between(3, 5));
                (near + 1.0, vec![first, second])
            }
            Entry::FakeJump => {
                let jump = Step {
                    jumps: true,
                    ..still(1)
                };
                let steps = vec![jump, walk(0.0, side, dice.between(9, 11))];
                (6.5 + dice.unit(), steps)
            }
            Entry::PauseAndSide => {
                let first = still(dice.between(3, 5));
                (near + 0.4, vec![first, walk(0.0, side, dice.between(3, 5))])
            }
            Entry::OutOfSight => (near + 1.2, vec![sight(1.0, 1.0, dice.between(7, 11))]),
            Entry::SightBait => {
                let first = sight(1.0, -1.0, dice.between(3, 5));
                (near + 1.4, vec![first, sight(1.0, 1.0, dice.between(4, 7))])
            }
            Entry::CrossSight => {
                let first = still(dice.between(2, 4));
                let second = sight(0.0, 1.0, dice.between(3, 5));
                let third = sight(1.0, -1.0, dice.between(3, 5));
                (near + 0.9, vec![first, second, third])
            }
        }
    }

    fn choose_entry(&mut self) -> Entry {
        if self.gaze.is_unseen {
            return Entry::Straight;
        }
        let last = self.entries.last;
        let chosen = self.pick(ENTRIES, last, Choice::Entry);
        let chosen = chosen.unwrap_or(Entry::Straight);
        self.entries.last = [Some(chosen), last[0]];
        chosen
    }

    fn plan_approach(&mut self) -> Approach {
        let rate = FEINT_RATE * self.boldness();
        let rate = self.habits.chance(Choice::Feints, rate);
        if !self.dice.chance(rate) {
            return Approach::default();
        }
        let kind = self.choose_entry();
        let (from, steps) = self.script(kind);
        Approach {
            kind: Some(kind),
            from,
            steps,
            ..Approach::default()
        }
    }

    pub(crate) fn enter(&mut self) -> Option<(f64, f64)> {
        let is_idle = self.since_hurt() > IDLE_TICKS
            && self.since_struck() > IDLE_TICKS
            && !self.is_winning();
        let is_busy = self.hunt.is_chasing || self.clicks.passes || self.tricks.current.is_some();
        if is_busy || !is_idle || self.flat > FAR {
            self.entries.current = None;
            return None;
        }
        let current = self.entries.current.take();
        let is_fresh = |at| self.tick - at <= AGAIN_TICKS;
        let current = current.filter(|approach| approach.began.is_none_or(is_fresh));
        let mut approach = match current {
            Some(approach) => approach,
            None => self.plan_approach(),
        };
        let keys = self.follow(&mut approach);
        self.entries.current = Some(approach);
        keys
    }

    fn follow(&mut self, approach: &mut Approach) -> Option<(f64, f64)> {
        let Some(kind) = approach.kind else {
            approach.began.get_or_insert(self.tick);
            return None;
        };
        if approach.began.is_none() {
            if self.flat > approach.from.max(3.4) || !self.is_grounded {
                return None;
            }
            approach.began = Some(self.tick);
            self.entries.judged = Some((kind, self.tick));
            self.chose(Choice::Entry(kind));
        }
        let mut at = self.since(approach.began);
        for step in &approach.steps {
            if at >= step.ticks {
                at -= step.ticks;
                continue;
            }
            let strays = step.side != 0.0 || step.sight != 0.0;
            if self.flat < CLOSE && (step.forward < 1.0 || strays && self.is_trading()) {
                return None;
            }
            self.wants_jump |= step.jumps && self.is_grounded;
            if step.sight == 0.0 {
                return Some((step.forward, step.side));
            }
            if approach.sight == 0.0 || step.sight > 0.0 && approach.steps.len() == 1 {
                approach.sight = self.out_of_sight();
            }
            return Some((step.forward, step.sight * approach.sight));
        }
        None
    }

    pub(crate) fn judge_entry(&mut self, has_worked: bool) {
        let Some((kind, at)) = self.entries.judged.take() else {
            return;
        };
        if self.tick - at <= JUDGED_TICKS {
            self.habits.learn(Choice::Entry(kind), has_worked);
            self.habits.learn(Choice::Feints, has_worked);
        }
    }
}

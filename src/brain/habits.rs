use std::collections::{BTreeMap, HashMap};
use std::mem::{Discriminant, discriminant};

use super::Brain;
use super::clicks::{Clicking, Wait};
use super::combos::Flow;
use super::entry::Entry;
use super::escape::Flight;
use super::resets::{Answer, Arrival, Turn};
use super::ruses::Ruse;
use super::walls::{Guard, WallPlan};

const LEARNING: f64 = 0.35;
const LEAST_WEIGHT: f64 = -2.2;
const MOST_WEIGHT: f64 = 1.2;
const REPEATED: f64 = 0.6;
const FADING: f64 = 0.9;
const BET_FADING: f64 = 0.92;
const MOST_NET: f64 = 1.5;
const REASON_TICKS: u64 = 40;
const BLAME: f64 = 2.5;
const CREDIT: f64 = 0.7;
const MOST_WORTH: f64 = 8.0;

pub(crate) const BET_TICKS: u64 = 25;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum Choice {
    Entry(Entry),
    Feints,
    Flight(Flight),
    FlightFrom { is_near: bool },
    Wait(Wait),
    Answer(Answer),
    Arrival(Arrival),
    Turn(Turn),
    Wall(WallPlan),
    Guard(Guard),
    Flow(Flow),
    Clicking(Clicking),
    Ruse(Ruse),
}

#[derive(Clone, Copy, Debug)]
struct Bet {
    choice: Choice,
    due: u64,
    struck: i32,
    taken: i32,
}

#[derive(Debug, Default)]
pub(crate) struct Habits {
    worth: BTreeMap<Choice, f64>,
    usual: HashMap<Discriminant<Choice>, f64>,
    bets: Vec<Bet>,
    latest: Option<(Choice, u64)>,
    culprit: Option<Choice>,
    merit: Option<Choice>,
}

impl Habits {
    fn worth(&self, choice: Choice) -> f64 {
        self.worth.get(&choice).copied().unwrap_or_default()
    }

    pub(crate) fn dislike(&mut self, choice: Choice) {
        *self.worth.entry(choice).or_default() -= 1.0;
    }

    pub(crate) fn learn(&mut self, choice: Choice, has_worked: bool) {
        let step = if has_worked { 1.0 } else { -1.0 };
        let worth = self.worth.entry(choice).or_default();
        *worth = (*worth + step) * FADING;
    }

    pub(crate) fn chance(&self, choice: Choice, rate: f64) -> f64 {
        let learned = rate * (self.worth(choice) * LEARNING / 2.0).exp();
        learned.min(1.0).max(rate / 2.0)
    }
}

impl Brain {
    pub(crate) fn pick<T: Copy + PartialEq>(
        &mut self,
        options: &[(T, f64)],
        last: [Option<T>; 2],
        as_choice: fn(T) -> Choice,
    ) -> Option<T> {
        let weight = |&(kind, prior): &(T, f64)| {
            let learned = self.habits.worth(as_choice(kind)) * LEARNING;
            let weight = learned.clamp(LEAST_WEIGHT, MOST_WEIGHT).exp() * prior;
            match last {
                [Some(one), Some(other)] if one == kind && other == kind => 0.0,
                [Some(one), _] if one == kind => weight * REPEATED,
                _ => weight,
            }
        };
        let weights: Vec<f64> = options.iter().map(weight).collect();
        let mut at = self.dice.unit() * weights.iter().sum::<f64>();
        let mut chosen = None;
        for (&(kind, _), weight) in options.iter().zip(weights) {
            if weight == 0.0 {
                continue;
            }
            chosen = Some(kind);
            at -= weight;
            if at <= 0.0 {
                break;
            }
        }
        chosen
    }

    pub(crate) fn chose(&mut self, choice: Choice) {
        self.habits.latest = Some((choice, self.tick));
    }

    pub(crate) fn bet(&mut self, choice: Choice, ticks: u64) {
        self.chose(choice);
        self.habits.bets.push(Bet {
            choice,
            due: self.tick + ticks,
            struck: self.struck_all,
            taken: self.taken_all,
        });
    }

    pub(crate) fn settle_bets(&mut self) {
        let habits = &mut self.habits;
        let due = habits.bets.extract_if(.., |bet| self.tick >= bet.due);
        for bet in due {
            let net = f64::from((self.struck_all - bet.struck) - (self.taken_all - bet.taken));
            let usual = habits.usual.entry(discriminant(&bet.choice)).or_default();
            let surprise = (net - *usual).clamp(-MOST_NET, MOST_NET);
            *usual += (net - *usual) * 0.1;
            let worth = habits.worth.entry(bet.choice).or_default();
            *worth = BET_FADING * *worth + 1.5 * surprise;
        }
    }

    fn reason(&self) -> Option<Choice> {
        let (choice, at) = self.habits.latest?;
        (self.tick - at <= REASON_TICKS).then_some(choice)
    }

    pub(crate) fn note_culprit(&mut self) {
        self.habits.culprit = self.reason();
    }

    pub(crate) fn note_merit(&mut self) {
        self.habits.merit = self.reason();
    }

    pub(crate) fn blame_culprit(&mut self) {
        if let Some(culprit) = self.habits.culprit {
            let worth = self.habits.worth.entry(culprit).or_default();
            *worth = (*worth - BLAME).max(-MOST_WORTH);
        }
    }

    pub(crate) fn credit_merit(&mut self) {
        if let Some(merit) = self.habits.merit {
            let worth = self.habits.worth.entry(merit).or_default();
            *worth = (*worth + CREDIT).min(MOST_WORTH);
        }
    }
}

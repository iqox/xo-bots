use super::Brain;
use crate::mode::{MIDFIGHT_DAMAGE, Mode};

const FULL_HEALTH: f64 = 20.0;
const NEARLY_DEAD: f64 = 4.0;
const WEAK: f64 = 5.0;
const BEHIND: f64 = 3.0;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Feeling {
    Finishing,
    Weak,
    Losing,
}

#[derive(Debug)]
pub(crate) struct Mood {
    feeling: Option<Feeling>,
    health: f64,
    rival_health: f64,
}

impl Default for Mood {
    fn default() -> Self {
        Self {
            feeling: None,
            health: FULL_HEALTH,
            rival_health: FULL_HEALTH,
        }
    }
}

impl Brain {
    pub(crate) fn feel_health(&mut self, health: f64) {
        let gained = health - self.mood.health;
        self.mood.health = health;
        if gained > 0.0 && gained < 3.0 {
            self.mood.rival_health = (self.mood.rival_health + gained).min(FULL_HEALTH);
        } else if gained > 5.0 {
            self.mood.rival_health = FULL_HEALTH;
        }
    }

    pub(crate) fn wound_rival(&mut self) {
        if self.mode == Mode::Midfight {
            let left = self.mood.rival_health - f64::from(MIDFIGHT_DAMAGE);
            self.mood.rival_health = left.max(0.0);
        }
    }

    pub(crate) fn renew_rival(&mut self) {
        self.mood.rival_health = FULL_HEALTH;
        self.mood.feeling = None;
    }

    pub(crate) fn feel(&mut self) {
        let Mood {
            health,
            rival_health,
            feeling: was,
        } = self.mood;
        let feeling = if self.mode != Mode::Midfight {
            None
        } else if rival_health <= NEARLY_DEAD && health > rival_health {
            Some(Feeling::Finishing)
        } else if health <= WEAK {
            Some(Feeling::Weak)
        } else if health <= rival_health - BEHIND {
            Some(Feeling::Losing)
        } else {
            None
        };
        self.mood.feeling = feeling;
        if feeling != was && feeling == Some(Feeling::Losing) {
            self.styles.score(-2.0);
            self.styles.change_soon();
        }
    }

    pub(crate) fn patience(&self) -> i32 {
        match self.mood.feeling {
            Some(Feeling::Finishing) => 2,
            Some(Feeling::Weak | Feeling::Losing) => -1,
            None => 0,
        }
    }

    pub(crate) fn is_behind(&self) -> bool {
        self.mood.health <= self.mood.rival_health - BEHIND
    }

    fn is_tense(&self) -> bool {
        let feeling = self.mood.feeling;
        matches!(feeling, Some(Feeling::Finishing | Feeling::Weak))
    }

    pub(crate) fn boldness(&self) -> f64 {
        if self.is_tense() { 0.5 } else { 1.0 }
    }

    pub(crate) fn is_sober(&mut self) -> bool {
        self.is_tense() && self.dice.chance(0.6)
    }
}

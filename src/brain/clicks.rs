use super::Brain;
use super::habits::Choice;
use super::ruses::Trigger;

const FARTHEST: f64 = 9.0;
const REACHABLE: f64 = 3.7;
const UNREACHABLE: f64 = 4.3;
const STEADY_SPACE: f64 = 5.0;
const WAIT_SPACE: f64 = 3.3;
const WAIT_JUDGED_TICKS: u64 = 20;
const EARLY_RATE: f64 = 0.5;
const PASS_RATE: f64 = 0.25;
const PASS_SPACE: f64 = 2.2;
const EAGERNESS: f64 = 0.17;
const LATE_BEAT_RATE: f64 = 0.1;
const FOOLED_TICKS: u64 = 4;
const CLICKING_BET_TICKS: u64 = 30;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum Clicking {
    Steady(u8),
    Timed(u8),
}

const CLICKINGS: &[(Clicking, f64)] = &[
    (Clicking::Steady(10), 1.0),
    (Clicking::Steady(14), 1.0),
    (Clicking::Steady(20), 1.0),
    (Clicking::Timed(1), 0.1),
    (Clicking::Timed(2), 0.2),
    (Clicking::Timed(4), 0.4),
    (Clicking::Timed(6), 0.6),
    (Clicking::Timed(8), 0.8),
    (Clicking::Timed(9), 0.8),
    (Clicking::Timed(10), 1.0),
    (Clicking::Timed(12), 1.0),
    (Clicking::Timed(14), 1.0),
    (Clicking::Timed(16), 1.0),
    (Clicking::Timed(20), 1.0),
];

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct Wait(u8);

const WAITS: &[(Wait, f64)] = &[
    (Wait(0), 0.7),
    (Wait(1), 1.0),
    (Wait(2), 1.0),
    (Wait(3), 0.7),
    (Wait(4), 0.4),
];

#[derive(Debug, Default)]
pub(crate) struct Clicks {
    pub(crate) passes: bool,
    pub(crate) through_until: u64,
    pub(crate) fooled_at: Option<u64>,
    pub(crate) beat: u64,
    is_early: bool,
    again_at: u64,
    guessed_at: Option<u64>,
    gap: f64,
    wariness: f64,
    clicking: Option<(Clicking, u64)>,
    last_clickings: [Option<Clicking>; 2],
    next: f64,
    held: u64,
    wait: Option<Wait>,
    last_waits: [Option<Wait>; 2],
    judged_wait: Option<Wait>,
    waits_from: u64,
}

impl Clicks {
    pub(crate) fn forget_plans(&mut self) {
        self.passes = false;
        self.is_early = false;
    }
}

impl Brain {
    pub(crate) fn set_beat(&mut self) {
        let is_late = self.dice.chance(LATE_BEAT_RATE * (1.0 - self.resets.rate));
        self.clicks.beat = if is_late { 11 } else { 10 };
    }

    pub(crate) fn wants_click(&mut self) -> bool {
        if self.flat >= FARTHEST || self.is_peaceful() {
            return false;
        }
        let ruse = self.ruses.now.map(|ruse| ruse.trigger);
        let is_reachable = self.flat <= REACHABLE;
        let is_ruse = match ruse {
            Some(Trigger::Held | Trigger::Miss) => !is_reachable,
            Some(Trigger::Waits) => true,
            Some(Trigger::Usual) | None => false,
        };
        if is_ruse {
            self.clicks.gap = self.flat;
            return ruse == Some(Trigger::Miss) && self.flat > UNREACHABLE;
        }
        let may_guess = !self.clicks.passes && !self.hunt.is_chasing;
        if may_guess && self.guesses_wrong() {
            return true;
        }
        let is_at_wall = self.walls.is_pinning || self.walls.is_rival_near && self.is_winning();
        if is_at_wall && self.flat <= STEADY_SPACE {
            return true;
        }
        if self.awaits_fall() || self.hesitates() {
            return false;
        }
        if let Some(clicks) = self.opens() {
            return clicks;
        }
        let is_fooled = self.since(self.clicks.fooled_at) <= FOOLED_TICKS;
        if self.has_begun_trick() || self.flat > REACHABLE || is_fooled {
            return false;
        }
        self.is_time_to_click()
    }

    fn opens(&mut self) -> Option<bool> {
        let has_trick = self.tricks.current.is_some();
        let is_pushed = self.since_hurt() <= 3;
        if self.clicks.passes && !self.hunt.is_chasing && self.flat < 5.5 && !has_trick {
            if self.flat > PASS_SPACE && !is_pushed {
                return Some(false);
            }
            self.clicks.forget_plans();
            if !is_pushed {
                self.clicks.through_until = self.tick + 7;
            }
            return Some(true);
        }
        if self.since_hurt() <= 25 || self.since_struck() <= 25 {
            return None;
        }
        if self.flat > 5.5 {
            self.clicks.is_early = self.dice.chance(EARLY_RATE);
            self.clicks.passes = self.dice.chance(PASS_RATE);
        }
        let is_coming = self.flat > REACHABLE && self.flat < 5.3;
        if !self.clicks.is_early || !is_coming || has_trick {
            return None;
        }
        if self.tick < self.clicks.again_at {
            return Some(false);
        }
        self.clicks.again_at = self.tick + self.dice.between(2, 4);
        Some(true)
    }

    fn is_time_to_click(&mut self) -> bool {
        let clicking = match self.clicks.clicking {
            Some((clicking, until)) if self.tick < until => clicking,
            _ => self.choose_clicking(),
        };
        let rate = match clicking {
            Clicking::Timed(_) if self.since_struck() < self.clicks.beat => return false,
            Clicking::Steady(rate) | Clicking::Timed(rate) => f64::from(rate),
        };
        let now = self.tick as f64;
        if now < self.clicks.next {
            return false;
        }
        let pause = 20.0 / rate * (0.9 + 0.2 * self.dice.unit());
        self.clicks.next = self.clicks.next.max(now - 1.0) + pause;
        !self.holds()
    }

    fn choose_clicking(&mut self) -> Clicking {
        let last = self.clicks.last_clickings;
        let clicking = self.pick(CLICKINGS, last, Choice::Clicking);
        let clicking = clicking.unwrap_or(Clicking::Steady(10));
        self.clicks.last_clickings = [Some(clicking), last[0]];
        let until = self.tick + self.dice.between(30, 60);
        self.clicks.clicking = Some((clicking, until));
        self.bet(Choice::Clicking(clicking), CLICKING_BET_TICKS);
        clicking
    }

    fn holds(&mut self) -> bool {
        let hold = self.styles.current.plan().hold;
        let has_just_hit = self.struck_at > self.hurt_at && self.since_struck() <= 13;
        if hold == 0 || self.since_hurt() <= 6 || has_just_hit || self.flat > 3.6 {
            self.clicks.held = 0;
            return false;
        }
        let holds = self.clicks.held < hold;
        self.clicks.held += u64::from(holds);
        holds
    }

    fn guesses_wrong(&mut self) -> bool {
        let closing = self.clicks.gap - self.flat;
        self.clicks.gap = self.flat;
        self.clicks.wariness *= 0.995;
        let is_near = self.flat > 3.4 && self.flat < 4.6;
        let is_coming = is_near && closing > 0.1 && self.flat - closing * 3.0 < 3.3;
        if !is_coming
            || self.tricks.current.is_some()
            || self.since_hurt() <= 12
            || self.since(self.clicks.guessed_at) <= 15
        {
            return false;
        }
        self.clicks.guessed_at = Some(self.tick);
        let rate = EAGERNESS * (1.0 - self.clicks.wariness);
        if !self.dice.chance(rate) {
            return false;
        }
        self.clicks.fooled_at = Some(self.tick);
        self.clicks.wariness = (self.clicks.wariness + 0.25).min(0.8);
        true
    }

    fn hesitates(&mut self) -> bool {
        let is_busy = self.tricks.current.is_some() || self.hunt.is_chasing;
        if is_busy || self.since_hurt() <= 12 || self.since_struck() <= 20 {
            self.clicks.wait = None;
            return false;
        }
        if self.flat > WAIT_SPACE {
            if self.flat > WAIT_SPACE + 0.8 {
                self.clicks.wait = None;
            }
            return false;
        }
        if self.clicks.wait.is_none() {
            let last = self.clicks.last_waits;
            let wait = self.pick(WAITS, last, Choice::Wait);
            let wait = wait.unwrap_or(Wait(1));
            self.clicks.last_waits = [Some(wait), last[0]];
            self.clicks.wait = Some(wait);
            self.clicks.judged_wait = Some(wait);
            self.clicks.waits_from = self.tick;
            self.chose(Choice::Wait(wait));
        }
        let Wait(ticks) = self.clicks.wait.unwrap_or(Wait(0));
        self.tick - self.clicks.waits_from < u64::from(ticks)
    }

    pub(crate) fn judge_wait(&mut self, has_worked: bool) {
        let wait = self.clicks.judged_wait.take();
        let is_recent = self.tick - self.clicks.waits_from <= WAIT_JUDGED_TICKS;
        if let Some(wait) = wait.filter(|_| is_recent) {
            self.habits.learn(Choice::Wait(wait), has_worked);
        }
    }
}

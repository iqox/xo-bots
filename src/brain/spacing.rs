use super::Brain;
use super::fingers::LEAST_TICKS;
use super::space::{Point, flat_between};
use crate::mode::Mode;

const RATE: f64 = 0.5;
const MOST_IN_A_ROW: u32 = 2;
const HITS: [u64; 2] = [2, 4];
const LEAST_HURT_TICKS: u64 = 12;
const FROM_STRUCK: u64 = 2;
const HIT_SPACE: f64 = 3.0;
const LOST_SPACE: f64 = 3.1;
const FARTHEST: f64 = 6.0;
const SPRINT: f64 = 0.1274;
const WALK: f64 = 0.098;
const GLIDE: f64 = 0.0255;
const GROUND_DRAG: f64 = 0.546;
const AIR_DRAG: f64 = 0.91;
const USUAL_PACE: f64 = -0.28;
const PACE_RATE: f64 = 0.05;
const GRAVITY: f64 = 0.08;
const FALL_DRAG: f64 = 0.98;

#[derive(Debug)]
pub(crate) struct Spacing {
    was_at: Option<Point>,
    speed: f64,
    rival_pace: f64,
    hits: u64,
    in_a_row: u32,
}

impl Default for Spacing {
    fn default() -> Self {
        Self {
            was_at: None,
            speed: 0.0,
            rival_pace: USUAL_PACE,
            hits: 0,
            in_a_row: 0,
        }
    }
}

impl Brain {
    pub(crate) fn feel_speed(&mut self) {
        let was_at = self.spacing.was_at.replace(self.at).unwrap_or(self.at);
        self.spacing.speed = flat_between(was_at, self.rival.at) - self.flat;
        let is_walking = self.rival.at[1] <= 0.0 && self.rival.seen[1] <= 0.0;
        if is_walking && self.flat < FARTHEST {
            let off = self.rival_speed() - self.spacing.rival_pace;
            self.spacing.rival_pace += off * PACE_RATE;
        }
    }

    pub(crate) fn plan_spacing(&mut self) {
        let may_measure = self.spacing.in_a_row < MOST_IN_A_ROW;
        let measures = may_measure && self.dice.chance(RATE);
        let [least, most] = HITS;
        self.spacing.hits = if measures {
            self.dice.between(least, most)
        } else {
            0
        };
        self.spacing.in_a_row = if measures {
            self.spacing.in_a_row + 1
        } else {
            0
        };
    }

    fn rival_speed(&self) -> f64 {
        self.flat - flat_between(self.rival.seen, self.at)
    }

    pub(crate) fn space_out(&mut self) -> Option<(f64, f64)> {
        let struck = self.since_struck();
        let is_starting = self.mode == Mode::Midfight
            && (1..=self.spacing.hits).contains(&u64::from(self.landed))
            && self.since_hurt() > LEAST_HURT_TICKS
            && (FROM_STRUCK..=self.clicks.beat).contains(&struck)
            && self.flat < FARTHEST
            && self.is_grounded;
        if !is_starting {
            return None;
        }
        let steps_back = self.fingers.forward() < 0.0;
        let is_close = self.space_when_ready(1.0, 1) <= HIT_SPACE;
        let is_late = !steps_back && self.space_when_ready(-1.0, LEAST_TICKS) > LOST_SPACE;
        let forward = if is_close && !is_late && !self.walls.is_cornered {
            -1.0
        } else {
            1.0
        };
        Some((forward, 0.0))
    }

    fn space_when_ready(&self, key: f64, held: u64) -> f64 {
        let ticks = self.clicks.beat.saturating_sub(self.since_struck());
        let mut own = self.spacing.speed * GROUND_DRAG;
        let mut rival = self.rival_speed();
        let mut height = self.rival.at[1];
        let mut rise = height - self.rival.seen[1];
        let mut space = self.flat;
        for tick in 0..ticks {
            let key = if tick < held { key } else { 1.0 };
            own += key * if key > 0.0 { SPRINT } else { WALK };
            space -= own;
            own *= GROUND_DRAG;
            let is_high = height > 0.0;
            rival = if is_high {
                rival * AIR_DRAG - GLIDE
            } else {
                rival + (self.spacing.rival_pace - rival) * (1.0 - GROUND_DRAG)
            };
            space += rival;
            rise = (rise - GRAVITY) * FALL_DRAG;
            height = (height + rise).max(0.0);
        }
        space
    }
}

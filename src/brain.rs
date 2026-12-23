mod clicks;
mod combos;
mod dice;
mod entry;
mod escape;
mod fingers;
mod gaze;
mod habits;
mod hunt;
mod idle;
mod mood;
mod resets;
mod ruses;
mod space;
mod spacing;
mod style;
mod tricks;
mod walls;

use xo_server::api::Steering;

use self::clicks::Clicks;
use self::combos::Combos;
use self::dice::Dice;
use self::entry::Entries;
use self::escape::Escapes;
use self::fingers::Fingers;
use self::gaze::Gaze;
use self::habits::Habits;
use self::hunt::Hunt;
use self::idle::Idle;
use self::mood::Mood;
use self::resets::Resets;
use self::ruses::Ruses;
use self::space::{Point, flat_between};
use self::spacing::Spacing;
use self::style::Styles;
use self::tricks::Tricks;
use self::walls::Walls;
use crate::mode::Mode;

const LONG_AGO: u64 = u64::MAX;
const HIGH: f64 = 0.6;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct View {
    pub position: [f32; 3],
    pub health: f32,
    pub rival: [f32; 3],
    pub rival_pitch: f32,
    pub rival_yaw: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Keys {
    pub steering: Steering,
    pub clicks: bool,
}

#[derive(Debug, Default)]
struct Rival {
    at: Point,
    seen: Point,
    yaw: f64,
    pitch: f64,
}

#[derive(Debug)]
pub struct Brain {
    mode: Mode,
    half: f64,
    dice: Dice,
    tick: u64,
    at: Point,
    yaw: f64,
    pitch: f64,
    is_grounded: bool,
    was_pushed: bool,
    wants_jump: bool,
    rival: Rival,
    flat: f64,
    look: f64,
    hurt_at: Option<u64>,
    struck_at: Option<u64>,
    combo: i32,
    landed: u32,
    taken_all: i32,
    struck_all: i32,
    habits: Habits,
    styles: Styles,
    entries: Entries,
    escapes: Escapes,
    gaze: Gaze,
    resets: Resets,
    walls: Walls,
    combos: Combos,
    tricks: Tricks,
    clicks: Clicks,
    hunt: Hunt,
    idle: Idle,
    mood: Mood,
    ruses: Ruses,
    spacing: Spacing,
    fingers: Fingers,
}

impl Brain {
    #[must_use]
    pub fn new(mode: Mode, half_of_arena: f32, seed: u64) -> Self {
        Self {
            mode,
            half: f64::from(half_of_arena),
            dice: Dice::new(seed),
            tick: 0,
            at: [0.0; 3],
            yaw: 0.0,
            pitch: 0.0,
            is_grounded: true,
            was_pushed: false,
            wants_jump: false,
            rival: Rival::default(),
            flat: f64::INFINITY,
            look: 0.0,
            hurt_at: None,
            struck_at: None,
            combo: 0,
            landed: 0,
            taken_all: 0,
            struck_all: 0,
            habits: Habits::default(),
            styles: Styles::default(),
            entries: Entries::default(),
            escapes: Escapes::default(),
            gaze: Gaze::default(),
            resets: Resets::default(),
            walls: Walls::default(),
            combos: Combos::default(),
            tricks: Tricks::default(),
            clicks: Clicks::default(),
            hunt: Hunt::default(),
            idle: Idle::default(),
            mood: Mood::default(),
            ruses: Ruses::default(),
            spacing: Spacing::default(),
            fingers: Fingers::default(),
        }
    }

    pub fn play_in(&mut self, mode: Mode) {
        self.mode = mode;
        self.tricks.current = None;
        self.wants_jump = false;
        self.make_peace_end();
        self.renew_rival();
    }

    fn since(&self, at: Option<u64>) -> u64 {
        at.map_or(LONG_AGO, |at| self.tick - at)
    }

    fn since_hurt(&self) -> u64 {
        self.since(self.hurt_at)
    }

    fn since_struck(&self) -> u64 {
        self.since(self.struck_at)
    }

    fn is_winning(&self) -> bool {
        self.landed >= 1 && self.since_hurt() > 20 && self.since_struck() <= 25
    }

    fn is_trading(&self) -> bool {
        !self.is_winning() && self.since_hurt() <= 20 && self.since_struck() <= 20
    }

    fn is_rival_high(&self) -> bool {
        self.rival.at[1] > HIGH
    }

    pub fn was_hit(&mut self) {
        self.taken_all += 1;
        self.combo += 1;
        match self.combo {
            1 => self.note_culprit(),
            3 => {
                self.styles.score(-3.0);
                self.styles.change_soon();
                self.blame_culprit();
            }
            _ => {}
        }
        self.styles.score(-1.0);
        self.judge_wait(false);
        self.judge_entry(false);
        self.landed = 0;
        self.tricks.current = None;
        self.wants_jump = false;
        self.was_pushed = true;
        self.hurt_at = Some(self.tick);
        self.note_blow(false);
    }

    pub fn has_hit(&mut self) {
        self.struck_at = Some(self.tick);
        self.combo = 0;
        self.landed += 1;
        self.struck_all += 1;
        self.wound_rival();
        match self.landed {
            1 => {
                self.note_merit();
                self.plan_spacing();
            }
            3 => self.credit_merit(),
            _ => {}
        }
        self.set_beat();
        self.styles.score(1.0);
        self.judge_wait(true);
        self.judge_entry(true);
        self.mark_hit();
        self.perform();
        self.choose_flow();
        self.note_blow(true);
    }

    pub fn rival_clicked(&mut self) {
        self.note_activity();
    }

    pub fn rival_died(&mut self) {
        self.renew_rival();
    }

    pub fn think(&mut self, view: &View) -> Keys {
        self.tick += 1;
        self.look_around(view);
        if !self.is_peaceful() {
            self.escape();
        }
        self.turn_head();
        self.jump_reset();
        self.feel_walls();
        self.hunt();
        self.follow_gaze();
        self.read_reset();
        self.grow_bored();
        self.settle_bets();
        self.feel();
        self.notice_idleness();
        self.fool();
        let (mut forward, side) = match self.stay_away() {
            Some(keys) => keys,
            None => self.walk(),
        };
        let is_beaten = self.combo >= 2 && self.walls.guard.is_none();
        if self.mode == Mode::Sumo && is_beaten && !self.is_peaceful() && forward < 0.0 {
            forward = 1.0;
        }
        let jump = self.jumps();
        let (forward, side) = self.turned_keys(forward, side);
        let (forward, side) = self.hold_keys(forward, side);
        let clicks = self.wants_click();
        self.rival.seen = self.rival.at;
        Keys {
            steering: Steering {
                forward: forward as f32,
                sideways: side as f32,
                jump,
                sprint: forward > 0.0,
                sneak: false,
                pitch: self.pitch as f32,
                yaw: self.yaw as f32,
            },
            clicks,
        }
    }

    fn look_around(&mut self, view: &View) {
        self.at = view.position.map(f64::from);
        self.is_grounded = self.at[1] <= 0.001;
        if self.is_grounded && self.since_hurt() > 1 {
            self.was_pushed = false;
        }
        self.rival.at = view.rival.map(f64::from);
        self.rival.yaw = view.rival_yaw.into();
        self.rival.pitch = view.rival_pitch.into();
        if self.tick == 1 {
            self.rival.seen = self.rival.at;
            self.note_activity();
        }
        self.flat = flat_between(self.rival.at, self.at);
        self.feel_speed();
        let [x, z] = [0, 2].map(|axis| self.rival.at[axis] - self.at[axis]);
        self.look = (-x).atan2(z).to_degrees();
        self.feel_health(view.health.into());
        self.watch_height();
    }

    fn jumps(&mut self) -> bool {
        let trick = self.tricks.current;
        let waits = trick.is_some_and(|trick| trick.start == self.tick);
        let wants = self.wants_jump && !waits || self.leaps() || self.hops_away();
        let jumps = self.is_grounded && wants && !self.is_peaceful();
        self.wants_jump &= !jumps;
        jumps
    }
}

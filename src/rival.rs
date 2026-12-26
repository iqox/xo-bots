use std::collections::VecDeque;
use std::hash::{BuildHasher, RandomState};

use xo::{Bot, Player};

use crate::arena::Arena;
use crate::brain::{Brain, Keys, View};
use crate::mode::Mode;

const NAME: &str = "Bot";
const NAME_TAG: &str = "Vantorio";
const PIXELS: &[u8] = include_bytes!("../assets/vantorio.rgba");
const DELAY: u32 = 2;
const FACING_WEST: f32 = 90.0;

pub(crate) fn spawn(position: [f32; 3]) -> Option<Player> {
    Bot::new(NAME)
        .name_tag(NAME_TAG)
        .slim_skin(PIXELS)
        .at(position)
        .facing(FACING_WEST)
        .delay(DELAY)
        .spawn()
}

#[derive(Debug)]
pub(crate) struct Rival {
    pub(crate) id: Player,
    pub(crate) brain: Brain,
    is_hit: bool,
    on_the_way: VecDeque<(View, bool)>,
}

impl Rival {
    pub(crate) fn new(id: Player, mode: Mode, brain: Option<Brain>) -> Self {
        let seed = RandomState::new().hash_one(id);
        let mut brain = brain.unwrap_or_else(|| Brain::new(mode, Arena::half(), seed));
        brain.play_in(mode);
        Self {
            id,
            brain,
            is_hit: false,
            on_the_way: VecDeque::new(),
        }
    }

    pub(crate) fn is_hit(&mut self) {
        self.is_hit = true;
    }

    pub(crate) fn think(&mut self, now: View) -> Keys {
        let is_hit = std::mem::take(&mut self.is_hit);
        self.on_the_way.push_back((now, is_hit));
        let has_arrived = self.on_the_way.len() > DELAY as usize;
        let arrived = if has_arrived {
            self.on_the_way.pop_front()
        } else {
            None
        };
        let oldest = self.on_the_way.front().map_or(now, |(view, _)| *view);
        let (before, feels_hit) = arrived.unwrap_or((oldest, false));
        if feels_hit {
            self.brain.was_hit();
        }
        self.brain.think(&View {
            position: now.position,
            health: now.health,
            ..before
        })
    }
}

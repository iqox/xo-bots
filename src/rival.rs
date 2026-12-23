use std::collections::VecDeque;
use std::hash::{BuildHasher, RandomState};
use std::sync::Arc;

use xo_server::api::{PlayerId, Puppet, Skin};

use crate::arena::Arena;
use crate::brain::{Brain, Keys, View};
use crate::mode::Mode;

const NAME: &str = "Bot";
const NAME_TAG: &str = "Vantorio";
const PIXELS: &[u8] = include_bytes!("../assets/vantorio.rgba");
const SKIN_SIDE: u32 = 64;
const DELAY: u64 = 2;
const FACING_WEST: f32 = 90.0;

pub(crate) fn skin() -> Arc<Skin> {
    let skin = Skin::from_pixels(SKIN_SIDE, SKIN_SIDE, PIXELS.to_vec(), true);
    Arc::new(skin.unwrap_or_default())
}

pub(crate) fn puppet(skin: Arc<Skin>, position: [f32; 3]) -> Puppet {
    Puppet::new(NAME, skin)
        .name_tag(NAME_TAG)
        .at(position)
        .facing(FACING_WEST)
        .delay(DELAY)
}

#[derive(Debug)]
pub(crate) struct Rival {
    pub(crate) id: PlayerId,
    pub(crate) brain: Brain,
    is_hit: bool,
    on_the_way: VecDeque<(View, bool)>,
}

impl Rival {
    pub(crate) fn new(id: PlayerId, mode: Mode, brain: Option<Brain>) -> Self {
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
        let has_arrived = self.on_the_way.len() as u64 > DELAY;
        let arrived = self.on_the_way.pop_front_if(|_| has_arrived);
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

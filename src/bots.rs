use std::collections::BTreeMap;
use std::sync::Arc;

use xo_server::api::{
    Access, Argument, BlockBreak, BlockPlacement, Call, Caller, Combat, Command, Control, Damage,
    Death, Decision, EditError, GameMode, Hunger, ItemStack, Level, Module, Parameter,
    ParameterKind, PlayerId, PlayerProfile, PlayerView, Reply, Skin, Terrain,
};

use crate::arena::Arena;
use crate::brain::{Brain, View};
use crate::mode::Mode;
use crate::rival::{Rival, puppet, skin};

const LEAVE: &str = "leave";
const ORDERS: ParameterKind = ParameterKind::Choice {
    name: "BotsOrder",
    values: &[Mode::NAMES[0], Mode::NAMES[1], LEAVE],
};

#[derive(Debug)]
enum Site {
    Unused,
    Loading(Vec<(PlayerId, Mode)>),
    Built,
}

#[derive(Debug)]
pub struct Bots {
    arena: Arena,
    site: Site,
    skin: Arc<Skin>,
    rivals: BTreeMap<PlayerId, Rival>,
    known: BTreeMap<PlayerId, Brain>,
}

impl Default for Bots {
    fn default() -> Self {
        Self::at(Arena::default())
    }
}

impl Bots {
    #[must_use]
    pub fn at(arena: Arena) -> Self {
        Self {
            arena,
            site: Site::Unused,
            skin: skin(),
            rivals: BTreeMap::new(),
            known: BTreeMap::new(),
        }
    }

    fn admit(
        &mut self,
        level: &mut Control<'_, Self>,
        id: PlayerId,
        mode: Mode,
    ) -> Result<(), EditError> {
        match &mut self.site {
            Site::Built => self.enter(level, id, mode),
            Site::Loading(waiting) => {
                waiting.retain(|(other, _)| *other != id);
                waiting.push((id, mode));
            }
            Site::Unused => {
                level.keep_loaded(self.arena.zone(), Self::open)?;
                self.site = Site::Loading(vec![(id, mode)]);
            }
        }
        Ok(())
    }

    fn open(&mut self, level: &mut Control<'_, Self>) {
        level.set_combat(Combat::default());
        if let Err(error) = self.arena.build(level) {
            level.broadcast(error.to_string());
        }
        if let Site::Loading(waiting) = std::mem::replace(&mut self.site, Site::Built) {
            for (id, mode) in waiting {
                self.enter(level, id, mode);
            }
        }
    }

    fn stop_waiting(&mut self, id: PlayerId) -> bool {
        let Site::Loading(waiting) = &mut self.site else {
            return false;
        };
        let count = waiting.len();
        waiting.retain(|(other, _)| *other != id);
        waiting.len() < count
    }

    fn enter(&mut self, level: &mut Control<'_, Self>, id: PlayerId, mode: Mode) {
        if let Some(playing) = level.data(id) {
            *playing = Some(mode);
        }
        if let Some(mut player) = level.player(id) {
            player.keep_state();
            player.set_game_mode(GameMode::Adventure);
            player.set_hunger(Hunger::default()).pause_hunger(true);
            player.teleport(self.arena.entrance());
        }
        mode.dress(level, id);
        self.call_rival(level, id, mode);
    }

    fn call_rival(&mut self, level: &mut Control<'_, Self>, id: PlayerId, mode: Mode) {
        let position = self.arena.rival_entrance();
        self.dismiss_rival(level, id);
        match level.add_puppet(puppet(Arc::clone(&self.skin), position)) {
            Ok(rival) => {
                if let Some(playing) = level.data(rival) {
                    *playing = Some(mode);
                }
                mode.dress(level, rival);
                let brain = self.known.remove(&id);
                self.rivals.insert(id, Rival::new(rival, mode, brain));
            }
            Err(error) => level.tell(id, error.to_string()),
        }
    }

    fn dismiss_rival(&mut self, level: &mut Control<'_, Self>, id: PlayerId) {
        if let Some(rival) = self.rivals.remove(&id) {
            level.remove_puppet(rival.id);
            self.known.insert(id, rival.brain);
        }
    }

    fn are_foes(&self, one: PlayerId, other: PlayerId) -> bool {
        if Level::is_puppet(one) || Level::is_puppet(other) {
            let fights =
                |player, rival| self.rivals.get(&player).is_some_and(|own| own.id == rival);
            return fights(one, other) || fights(other, one);
        }
        true
    }

    fn leave(&mut self, level: &mut Control<'_, Self>, id: PlayerId) -> bool {
        let was_playing = level.data(id).and_then(Option::take).is_some();
        self.dismiss_rival(level, id);
        if was_playing && let Some(mut player) = level.player(id) {
            player.pause_hunger(false);
            player.restore_state();
        }
        was_playing
    }
}

impl Module for Bots {
    type Player = Option<Mode>;

    fn commands(&self) -> Vec<Command> {
        vec![Command {
            name: "bots",
            aliases: &[],
            description: "Enters or leaves the practice arena",
            access: Access::Player,
            overloads: vec![vec![Parameter::required("order", ORDERS)]],
        }]
    }

    fn run(
        &mut self,
        level: &mut Control<'_, Self>,
        caller: Caller,
        call: &Call,
    ) -> Result<Vec<Reply>, Reply> {
        let Caller::Player(id) = caller else {
            return Err(Reply::failed("Only players can practice"));
        };
        let [Argument::Choice(order)] = call.arguments.as_slice() else {
            return Err(Reply::failed("Choose sumo, midfight, or leave"));
        };
        if let Some(mode) = Mode::named(order) {
            self.admit(level, id, mode)
                .map_err(|error| Reply::failed(error.to_string()))?;
            return Ok(vec![Reply::done(format!("You are practicing {order}"))]);
        }
        if self.stop_waiting(id) || self.leave(level, id) {
            Ok(vec![Reply::done("You left the arena")])
        } else {
            Err(Reply::failed("You are not in the arena"))
        }
    }

    fn may_hurt(
        &mut self,
        victim: &mut PlayerView<'_, Self::Player>,
        attacker: Option<&mut PlayerView<'_, Self::Player>>,
        damage: &mut Damage,
    ) -> Decision {
        let Some(attacker) = attacker else {
            return Decision::allow_if(victim.data.is_none(), "");
        };
        if victim.data != attacker.data || !self.are_foes(victim.id, attacker.id) {
            return Decision::refuse("");
        }
        if let Some(mode) = victim.data {
            mode.apply(damage);
        }
        Decision::Allow
    }

    fn may_die(
        &mut self,
        player: &mut PlayerView<'_, Self::Player>,
        death: &mut Death,
    ) -> Decision {
        if player.data.is_none() {
            return Decision::Allow;
        }
        death.keeps_items = true;
        death.respawns_at_once = true;
        death.respawn = if Level::is_puppet(player.id) {
            self.arena.rival_entrance()
        } else {
            self.arena.entrance()
        };
        Decision::Allow
    }

    fn may_break(
        &mut self,
        player: &mut PlayerView<'_, Self::Player>,
        _: &Terrain<'_>,
        _: &mut BlockBreak,
    ) -> Decision {
        Decision::allow_if(player.data.is_none(), "")
    }

    fn may_place(
        &mut self,
        player: &mut PlayerView<'_, Self::Player>,
        _: &Terrain<'_>,
        _: &BlockPlacement,
    ) -> Decision {
        Decision::allow_if(player.data.is_none(), "")
    }

    fn may_drop(&mut self, player: &mut PlayerView<'_, Self::Player>, _: &ItemStack) -> Decision {
        Decision::allow_if(player.data.is_none(), "")
    }

    fn left(&mut self, level: &mut Control<'_, Self>, id: PlayerId, _: &PlayerProfile) {
        self.stop_waiting(id);
        self.dismiss_rival(level, id);
        self.known.remove(&id);
    }

    fn hurt(&mut self, _: &mut Control<'_, Self>, id: PlayerId, damage: &Damage) {
        let attacker = damage.cause.attacker().filter(|_| damage.push.is_some());
        let mut rivals = self.rivals.iter_mut();
        if let Some(attacker) = attacker
            && let Some((player, rival)) =
                rivals.find(|(player, _)| [id, attacker].contains(player))
        {
            if *player == id {
                rival.brain.has_hit();
            } else {
                rival.is_hit();
            }
        }
    }

    fn died(&mut self, level: &mut Control<'_, Self>, _: PlayerId, death: &Death) {
        if let Some(killer) = death.killer {
            dress(level, killer);
        }
    }

    fn respawned(&mut self, level: &mut Control<'_, Self>, id: PlayerId) {
        dress(level, id);
        if let Some(rival) = self.rivals.get_mut(&id) {
            rival.brain.rival_died();
        }
    }

    fn swung(&mut self, _: &mut Control<'_, Self>, id: PlayerId) {
        if let Some(rival) = self.rivals.get_mut(&id) {
            rival.brain.rival_clicked();
        }
    }

    fn ticked(&mut self, level: &mut Control<'_, Self>) {
        for (&id, rival) in &mut self.rivals {
            if let Some(view) = view(self.arena, level, rival.id, id) {
                let keys = rival.think(view);
                level.steer(rival.id, keys.steering);
                if keys.clicks {
                    level.click(rival.id);
                }
            }
        }
    }
}

fn dress(level: &mut Control<'_, Bots>, id: PlayerId) {
    if let Some(mode) = level.data(id).and_then(|mode| *mode) {
        mode.dress(level, id);
    }
}

fn view(
    arena: Arena,
    level: &mut Control<'_, Bots>,
    own: PlayerId,
    rival: PlayerId,
) -> Option<View> {
    let level: &Level = level;
    let (own, rival) = (level.player(own)?, level.player(rival)?);
    let [rival_pitch, rival_yaw, _] = rival.rotation();
    Some(View {
        position: arena.within(own.position()),
        health: own.health().ceil(),
        rival: arena.within(rival.position()),
        rival_pitch,
        rival_yaw,
    })
}

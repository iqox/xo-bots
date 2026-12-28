#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod arena;
mod brain;
mod mode;
mod rival;

use std::collections::BTreeMap;

use xo::*;

pub use crate::brain::{Brain, Keys, View};
pub use crate::mode::Mode;

use crate::arena::Arena;
use crate::rival::{Rival, spawn};

const FULL_FOOD: u8 = 20;

#[derive(Default)]
enum Site {
    #[default]
    Unused,
    Loading {
        waiting: Vec<(Player, Mode)>,
        timer: Timer,
    },
    Built,
}

#[derive(Default)]
struct Bots {
    arena: Arena,
    site: Site,
    modes: BTreeMap<Player, Mode>,
    rivals: BTreeMap<Player, Rival>,
    known: BTreeMap<Player, Brain>,
}

#[derive(Choice)]
enum Order {
    Sumo,
    Midfight,
    Leave,
}

#[command("Enters or leaves the practice arena")]
fn bots(player: Player, order: Order, game: &mut Bots) -> Result<&'static str, &'static str> {
    match order {
        Order::Sumo => {
            admit(game, player, Mode::Sumo);
            Ok("You are practicing sumo")
        }
        Order::Midfight => {
            admit(game, player, Mode::Midfight);
            Ok("You are practicing midfight")
        }
        Order::Leave if stop_waiting(game, player) || leave_arena(game, player) => {
            Ok("You left the arena")
        }
        Order::Leave => Err("You are not in the arena"),
    }
}

#[event]
fn hurt(player: Player, attacker: Option<Player>, game: &mut Bots) -> Answer {
    let victim_mode = game.modes.get(&player).copied();
    let Some(attacker) = attacker else {
        return allow_if(victim_mode.is_none());
    };
    let attacker_mode = game.modes.get(&attacker).copied();
    if victim_mode != attacker_mode || !are_foes(game, player, attacker) {
        return deny("");
    }
    match victim_mode {
        Some(mode) => mode.apply(allow()),
        None => allow(),
    }
}

#[event]
fn dying(player: Player, game: &mut Bots) -> Answer {
    if !game.modes.contains_key(&player) {
        return allow();
    }
    let spot = if is_rival(game, player) {
        game.arena.rival_entrance()
    } else {
        game.arena.entrance()
    };
    allow().keep_items().respawn_at(spot)
}

#[event]
fn break_block(player: Player, game: &mut Bots) -> Answer {
    allow_if(!game.modes.contains_key(&player))
}

#[event]
fn place_block(player: Player, game: &mut Bots) -> Answer {
    allow_if(!game.modes.contains_key(&player))
}

#[event]
fn drop_item(player: Player, game: &mut Bots) -> Answer {
    allow_if(!game.modes.contains_key(&player))
}

#[event]
fn leave(player: Player, game: &mut Bots) {
    game.modes.remove(&player);
    stop_waiting(game, player);
    dismiss_rival(game, player);
    game.known.remove(&player);
}

#[event]
fn was_hurt(player: Player, attacker: Option<Player>, game: &mut Bots) {
    let Some(attacker) = attacker else {
        return;
    };
    if let Some(rival) = game.rivals.get_mut(&player)
        && rival.id == attacker
    {
        rival.brain.has_hit();
    } else if let Some(rival) = game.rivals.get_mut(&attacker)
        && rival.id == player
    {
        rival.is_hit();
    }
}

#[event]
fn death(killer: Option<Player>, game: &mut Bots) {
    if let Some(killer) = killer {
        dress(game, killer);
    }
}

#[event]
fn respawn(player: Player, game: &mut Bots) {
    dress(game, player);
    if let Some(rival) = game.rivals.get_mut(&player) {
        rival.brain.rival_died();
    }
}

#[event]
fn swing(player: Player, game: &mut Bots) {
    if let Some(rival) = game.rivals.get_mut(&player) {
        rival.brain.rival_clicked();
    }
}

#[event]
fn tick(game: &mut Bots) {
    for (&player, rival) in &mut game.rivals {
        if let Some(now) = view(game.arena, rival.id, player) {
            let keys = rival.think(now);
            rival.id.steer(keys.steering);
            if keys.clicks {
                rival.id.swing();
            }
        }
    }
}

fn admit(game: &mut Bots, player: Player, mode: Mode) {
    match &mut game.site {
        Site::Built => enter(game, player, mode),
        Site::Loading { waiting, .. } => {
            waiting.retain(|(other, _)| *other != player);
            waiting.push((player, mode));
        }
        Site::Unused => {
            game.arena.build();
            if game.arena.has_floor() {
                open(game);
                enter(game, player, mode);
            } else {
                let timer = every(1, check_floor);
                game.site = Site::Loading {
                    waiting: vec![(player, mode)],
                    timer,
                };
            }
        }
    }
}

fn check_floor(game: &mut Bots) {
    if game.arena.has_floor() {
        open(game);
    }
}

fn open(game: &mut Bots) {
    set_combat(Combat::new());
    if let Site::Loading { waiting, timer } = std::mem::replace(&mut game.site, Site::Built) {
        timer.cancel();
        for (player, mode) in waiting {
            if player.is_here() {
                enter(game, player, mode);
            }
        }
    } else {
        game.site = Site::Built;
    }
}

fn stop_waiting(game: &mut Bots, player: Player) -> bool {
    let Site::Loading { waiting, .. } = &mut game.site else {
        return false;
    };
    let count = waiting.len();
    waiting.retain(|(other, _)| *other != player);
    waiting.len() < count
}

fn enter(game: &mut Bots, player: Player, mode: Mode) {
    game.modes.insert(player, mode);
    player.keep_state();
    player.set_game_mode(GameMode::Adventure);
    player.set_food(FULL_FOOD);
    player.pause_hunger(true);
    player.teleport(game.arena.entrance());
    mode.dress(player);
    call_rival(game, player, mode);
}

fn call_rival(game: &mut Bots, player: Player, mode: Mode) {
    dismiss_rival(game, player);
    if let Some(rival) = spawn(game.arena.rival_entrance()) {
        game.modes.insert(rival, mode);
        mode.dress(rival);
        let brain = game.known.remove(&player);
        game.rivals.insert(player, Rival::new(rival, mode, brain));
    }
}

fn dismiss_rival(game: &mut Bots, player: Player) {
    if let Some(rival) = game.rivals.remove(&player) {
        game.modes.remove(&rival.id);
        rival.id.remove_bot();
        game.known.insert(player, rival.brain);
    }
}

fn leave_arena(game: &mut Bots, player: Player) -> bool {
    let was_playing = game.modes.remove(&player).is_some();
    dismiss_rival(game, player);
    if was_playing {
        player.pause_hunger(false);
        player.restore_state();
    }
    was_playing
}

fn is_rival(game: &Bots, player: Player) -> bool {
    game.rivals.values().any(|rival| rival.id == player)
}

fn are_foes(game: &Bots, one: Player, other: Player) -> bool {
    if is_rival(game, one) || is_rival(game, other) {
        let fights = |player, rival| game.rivals.get(&player).is_some_and(|own| own.id == rival);
        return fights(one, other) || fights(other, one);
    }
    true
}

fn dress(game: &Bots, player: Player) {
    if let Some(mode) = game.modes.get(&player).copied() {
        mode.dress(player);
    }
}

fn view(arena: Arena, own: Player, rival: Player) -> Option<View> {
    let own_pos = own.position()?;
    let rival_pos = rival.position()?;
    let [rival_pitch, rival_yaw] = rival.rotation()?;
    Some(View {
        position: arena.within([own_pos.x, own_pos.y, own_pos.z]),
        health: own.health().ceil(),
        rival: arena.within([rival_pos.x, rival_pos.y, rival_pos.z]),
        rival_pitch,
        rival_yaw,
    })
}

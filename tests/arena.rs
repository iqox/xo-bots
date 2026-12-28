use std::path::Path;
use std::process::Command;
use std::sync::OnceLock;

use xo_player::{FIRST_PUPPET_ID, Modules, PlayerId};
use xo_plugins::{Plugin, Plugins};
use xo_protocol::GameMode;
use xo_testing::{SPAWN, TestServer};

const ENTRANCE: [f32; 3] = [9_992.0, 100.0, 10_000.5];

fn plugin() -> Plugin {
    static PLUGIN: OnceLock<Plugin> = OnceLock::new();
    let load = || {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let target = Path::new(env!("CARGO_TARGET_TMPDIR")).join("bots");
        let built = Command::new(env!("CARGO"))
            .args(["build", "--release", "--locked"])
            .args(["--target", "wasm32-wasip1"])
            .arg("--manifest-path")
            .arg(root.join("Cargo.toml"))
            .arg("--target-dir")
            .arg(&target)
            .status();
        assert!(built.is_ok_and(|status| status.success()));
        let code = std::fs::read(target.join("wasm32-wasip1/release/xo_bots.wasm")).unwrap();
        Plugin::load("bots", &code).unwrap()
    };
    PLUGIN.get_or_init(load).clone()
}

fn server() -> (TestServer, PlayerId, PlayerId) {
    let plugins: Plugins = [plugin()].into_iter().collect();
    let modules = plugins.add_to(Modules::default());
    let mut server = match TestServer::with_modules(GameMode::Survival, &modules) {
        Ok(server) => server,
        Err(err) => unreachable!("{err}"),
    };
    server.start();
    server.ticks(3);
    let (ana, luis) = (server.join("Ana"), server.join("Luis"));
    server.ticks(3);
    (server, ana, luis)
}

fn enter(server: &mut TestServer, id: PlayerId, mode: &str) {
    let answer = server.run(id, &format!("/bots {mode}"));
    assert_eq!(answer, [format!("You are practicing {mode}")]);
    server.ticks(4);
    server.walk_to(id, ENTRANCE);
    server.ticks(2);
}

fn health(server: &TestServer, id: PlayerId) -> f32 {
    server.player(id).map_or(-1.0, |player| player.health())
}

fn held(server: &TestServer, id: PlayerId) -> Option<u16> {
    let held = server.player(id)?.inventory().held()?;
    Some(held.count)
}

fn look_around(server: &mut TestServer, id: PlayerId) {
    server.input(id, |input| input.yaw = (input.yaw + 7.0) % 180.0);
    server.tick();
}

fn rivals(server: &TestServer) -> Vec<PlayerId> {
    let ids = (FIRST_PUPPET_ID..FIRST_PUPPET_ID + 100).filter(|id| server.player(*id).is_some());
    ids.collect()
}

#[test]
fn the_arena_is_built_when_someone_practices() {
    let (mut server, ana, luis) = server();
    let wall = [9_975, 100, 9_975];
    assert_ne!(server.block_at(wall), Some("minecraft:stone_bricks"));
    assert_eq!(
        server.run(luis, "/bots other"),
        ["%commands.generic.syntax|/bots |other|"]
    );
    server.run(luis, "/bots sumo");
    assert_eq!(server.run(luis, "/bots leave"), ["You left the arena"]);
    enter(&mut server, ana, "sumo");
    assert_eq!(rivals(&server).len(), 1);
    let block = |x, y, z| server.block_at([x, y, z]);
    assert_eq!(block(9_990, 99, 10_000), Some("minecraft:smooth_stone"));
    assert_eq!(
        block(10_000, 99, 10_000),
        Some("minecraft:polished_andesite")
    );
    assert_eq!(block(10_000, 100, 10_000), Some("minecraft:air"));
    for corner in [9_975, 10_025] {
        assert_eq!(block(corner, 100, corner), Some("minecraft:stone_bricks"));
        let edge = block(corner, 110, corner);
        assert_eq!(edge, Some("minecraft:polished_andesite"));
    }
}

#[test]
fn midfight_takes_a_quarter_of_a_heart_with_each_hit() {
    let (mut server, ana, luis) = server();
    enter(&mut server, ana, "midfight");
    enter(&mut server, luis, "midfight");
    assert_eq!(held(&server, ana), Some(1));
    server.attack(ana, luis);
    assert_eq!(health(&server, luis), 19.5);
    server.ticks(10);
    server.attack(ana, luis);
    assert_eq!(health(&server, luis), 19.0);
}

#[test]
fn sumo_pushes_without_damage() {
    let (mut server, ana, luis) = server();
    enter(&mut server, ana, "sumo");
    enter(&mut server, luis, "sumo");
    assert_eq!(held(&server, ana), None);
    server.packets(luis);
    server.attack(ana, luis);
    let pushed = server.packets(luis);
    assert!(format!("{pushed:?}").contains("SetActorMotion"));
    assert_eq!(health(&server, luis), 20.0);
}

#[test]
fn everyone_gets_a_rival_with_the_same_name_and_skin() {
    let (mut server, ana, luis) = server();
    enter(&mut server, ana, "sumo");
    enter(&mut server, luis, "midfight");
    enter(&mut server, luis, "sumo");
    let ids = rivals(&server);
    assert_eq!(ids.len(), 2);
    for id in &ids {
        let profile = server.level().profile(*id);
        assert_eq!(profile.map(|profile| profile.name.as_str()), Some("Bot"));
        let skin = profile.map(|profile| (profile.skin.image.width, profile.skin.slim_arms));
        assert_eq!(skin, Some((64, true)));
    }
    assert_eq!(server.run(ana, "/bots leave"), ["You left the arena"]);
    assert_eq!(rivals(&server).len(), 1);
    server.leave(luis);
    server.tick();
    assert!(rivals(&server).is_empty());
}

#[test]
fn the_rival_comes_and_hits_only_its_player() {
    let (mut server, ana, luis) = server();
    enter(&mut server, luis, "midfight");
    let rival = rivals(&server).first().copied().unwrap();
    server.attack(ana, rival);
    assert_eq!(health(&server, rival), 20.0);
    for _ in 0..1_000 {
        look_around(&mut server, luis);
    }
    assert!(health(&server, luis) < 20.0);
    server.attack(luis, rival);
    assert_eq!(health(&server, rival), 19.5);
}

#[test]
fn the_loser_returns_at_once_and_both_are_ready_again() {
    let (mut server, ana, _) = server();
    enter(&mut server, ana, "midfight");
    let mut lowest = 20.0_f32;
    let mut has_recovered = false;
    for _ in 0..5_000 {
        look_around(&mut server, ana);
        let now = health(&server, ana);
        if lowest <= 0.5 && now == 20.0 && !has_recovered {
            let place = server.player(ana).map(|ana| ana.position());
            assert_eq!(place, Some(ENTRANCE));
        }
        has_recovered |= lowest <= 0.5 && now == 20.0;
        lowest = lowest.min(now);
        assert!(server.player(ana).is_some_and(|ana| ana.is_alive()));
    }
    assert!(has_recovered, "{lowest}");
}

#[test]
fn leaving_gives_everything_back() {
    let (mut server, ana, _) = server();
    assert!(server.hold(ana, "dirt", 40));
    assert_eq!(server.run(ana, "/bots leave"), ["You are not in the arena"]);
    enter(&mut server, ana, "sumo");
    enter(&mut server, ana, "midfight");
    assert_eq!(held(&server, ana), Some(1));
    assert_eq!(server.run(ana, "/bots leave"), ["You left the arena"]);
    assert_eq!(held(&server, ana), Some(40));
    let place = server.player(ana).map(|player| player.position());
    assert_eq!(place, Some(SPAWN));
}

#[test]
fn the_rules_only_touch_those_who_practice() {
    let (mut server, ana, luis) = server();
    let eva = server.join("Eva");
    server.attack(ana, luis);
    assert_eq!(health(&server, luis), 20.0);
    enter(&mut server, eva, "sumo");
    server.attack(ana, luis);
    let hurt = health(&server, luis);
    assert!(hurt < 20.0);
    enter(&mut server, ana, "midfight");
    server.attack(ana, eva);
    assert_eq!(health(&server, eva), 20.0);
    assert_eq!(health(&server, luis), hurt);
}

#[test]
fn twenty_players_practise_at_once_without_stopping_the_plugin() {
    let (mut server, _, _) = server();
    let players: Vec<PlayerId> = (1..=20)
        .map(|number| server.join(&format!("Player{number}")))
        .collect();
    server.ticks(3);
    for (index, &id) in players.iter().enumerate() {
        let mode = if index % 2 == 0 { "sumo" } else { "midfight" };
        assert_eq!(
            server.run(id, &format!("/bots {mode}")),
            [format!("You are practicing {mode}")]
        );
    }
    server.ticks(4);
    for &id in &players {
        server.walk_to(id, ENTRANCE);
    }
    assert_eq!(rivals(&server).len(), 20);
    server.ticks(200);
    assert_eq!(rivals(&server).len(), 20);
    assert_eq!(
        server.run(players[0], "/bots leave"),
        ["You left the arena"]
    );
    assert_eq!(rivals(&server).len(), 19);
}

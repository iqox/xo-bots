use xo_bots::{Brain, Keys, Mode, View};

const HALF: f32 = 24.5;
const SEEDS: u64 = 40;

fn view(tick: u16, own_z: f32, rival_y: f32) -> View {
    View {
        position: [0.0, 0.0, own_z],
        health: 20.0,
        rival: [0.0, rival_y, own_z + 2.4],
        rival_pitch: 0.0,
        rival_yaw: 170.0 + f32::from(tick % 4) * 3.0,
    }
}

fn combo(mode: Mode, seed: u64, own_z: f32) -> Vec<Keys> {
    let mut brain = Brain::new(mode, HALF, seed);
    let mut keys = Vec::new();
    for tick in 0..200 {
        if tick % 10 == 0 {
            brain.has_hit();
        }
        keys.push(brain.think(&view(tick, own_z, 1.4)));
    }
    keys
}

fn turns_away(keys: &[Keys]) -> bool {
    keys.iter().any(|keys| keys.steering.yaw.abs() > 100.0)
}

#[test]
fn only_sumo_shows_off_and_never_against_a_wall() {
    let count = |mode, own_z| {
        let shows_off = |seed: &u64| turns_away(&combo(mode, *seed, own_z));
        (0..SEEDS).filter(shows_off).count()
    };
    assert!((5..35).contains(&count(Mode::Sumo, 0.0)));
    assert_eq!(count(Mode::Midfight, 0.0), 0);
    assert_eq!(count(Mode::Sumo, 21.0), 0);
}

#[test]
fn every_combo_is_different_and_equal_seeds_repeat_it() {
    let one = combo(Mode::Midfight, 1, 0.0);
    assert_eq!(one, combo(Mode::Midfight, 1, 0.0));
    let others = (2..SEEDS).filter(|seed| combo(Mode::Midfight, *seed, 0.0) != one);
    assert_eq!(others.count(), 38);
}

#[test]
fn sumo_does_not_run_from_combos_but_midfight_sometimes_does() {
    let runs = |mode, seed| {
        let mut brain = Brain::new(mode, HALF, seed);
        let mut has_run = false;
        for tick in 0..200 {
            if tick % 10 == 0 {
                brain.was_hit();
            }
            let keys = brain.think(&view(tick, 0.0, 0.0)).steering;
            has_run |= tick >= 10 && (keys.forward < 0.0 || keys.yaw.abs() > 120.0);
        }
        has_run
    };
    assert!((0..SEEDS).all(|seed| !runs(Mode::Sumo, seed)));
    assert!((0..SEEDS).any(|seed| runs(Mode::Midfight, seed)));
}

#[test]
fn it_leaves_an_idle_player_alone_until_they_hit() {
    for mode in [Mode::Sumo, Mode::Midfight] {
        for seed in 0..SEEDS {
            let mut brain = Brain::new(mode, HALF, seed);
            let still = view(0, 0.0, 0.0);
            for _ in 0..300 {
                brain.think(&still);
            }
            for _ in 0..100 {
                let keys = brain.think(&still);
                assert!(!keys.clicks && keys.steering.forward == 0.0);
            }
            brain.was_hit();
            let mut thoughts = (0..300).map(|tick| brain.think(&view(tick, 0.0, 0.0)));
            assert!(thoughts.any(|keys| keys.clicks), "{mode:?} {seed}");
        }
    }
}

#[test]
fn it_looks_at_its_rival_and_sends_sound_keys() {
    for seed in 0..SEEDS {
        for keys in combo(Mode::Sumo, seed, 0.0) {
            let keys = keys.steering;
            assert!([-1.0, 0.0, 1.0].contains(&keys.forward), "{keys:?}");
            assert!([-1.0, 0.0, 1.0].contains(&keys.sideways), "{keys:?}");
            assert!(keys.pitch.abs() <= 89.0 && keys.yaw.abs() <= 180.0);
            assert_eq!(keys.sprint, keys.forward > 0.0);
        }
        let last = combo(Mode::Midfight, seed, 0.0).pop().unwrap_or_default();
        assert!(last.steering.yaw.abs() < 60.0, "{last:?}");
    }
}

#[test]
fn it_fights_again_when_the_mode_changes() {
    let mut brain = Brain::new(Mode::Sumo, HALF, 7);
    let still = view(0, 0.0, 0.0);
    for _ in 0..300 {
        brain.think(&still);
    }
    assert!(!brain.think(&still).clicks);
    brain.play_in(Mode::Midfight);
    let mut thoughts = (0..60).map(|_| brain.think(&still));
    assert!(thoughts.any(|keys| keys.clicks));
}

fn trades(mode: Mode, seed: u64) -> Vec<(u16, Keys)> {
    let mut brain = Brain::new(mode, HALF, seed);
    let mut keys = Vec::new();
    for tick in 0..220 {
        let since_hit = tick % 22;
        if since_hit == 0 {
            brain.has_hit();
        } else if since_hit == 1 {
            brain.was_hit();
        }
        let mut view = view(tick, 0.0, 0.0);
        view.rival[2] = 4.4;
        view.health = if tick < 60 { 20.0 } else { 12.0 };
        keys.push((tick, brain.think(&view)));
    }
    keys
}

#[test]
fn repeated_trades_make_it_confuse_its_rival_in_midfight() {
    let fights = |mode| (0..200).flat_map(move |seed| trades(mode, seed));
    let is_pushed = |tick: u16| (1..=5).contains(&(tick % 22));
    let steers = |fits: fn(Keys) -> bool| {
        fights(Mode::Midfight).any(|(tick, keys)| tick > 40 && tick % 22 < 12 && fits(keys))
    };
    assert!(steers(
        |keys| keys.steering.forward < 0.0 && keys.steering.sideways != 0.0
    ));
    assert!(steers(|keys| keys.steering.forward == 0.0 && !keys.clicks));
    assert!(steers(
        |keys| keys.steering.sideways != 0.0 && keys.steering.forward > 0.0
    ));
    assert!(steers(|keys| keys.steering.jump));
    assert!(steers(
        |keys| (30.0..80.0).contains(&keys.steering.yaw.abs())
    ));
    assert!(steers(|keys| keys.steering.yaw.abs() > 140.0));
    let walks_on =
        |(tick, keys): (u16, Keys)| tick < 22 || keys.steering.forward > 0.0 || !is_pushed(tick);
    assert!(fights(Mode::Midfight).all(walks_on));
    let is_still =
        |(tick, keys): (u16, Keys)| (1..12).contains(&(tick % 22)) && keys.steering.forward == 0.0;
    assert!(!fights(Mode::Sumo).any(is_still));
}

fn first_hits(mode: Mode) -> Vec<f32> {
    let mut hits = Vec::new();
    for seed in 0..200 {
        let mut brain = Brain::new(mode, HALF, seed);
        let mut space = 6.0;
        for tick in 0..60 {
            let mut view = view(tick, 0.0, 0.0);
            view.rival[2] = space;
            let keys = brain.think(&view);
            if keys.clicks && space <= 3.7 {
                hits.push(space);
                break;
            }
            space = (space - 0.28 * (1.0 + keys.steering.forward)).max(0.8);
        }
    }
    hits
}

#[test]
fn both_modes_land_the_first_hit_from_the_same_distance() {
    let farthest = |mode| first_hits(mode).into_iter().fold(0.0, f32::max);
    let (sumo, midfight) = (farthest(Mode::Sumo), farthest(Mode::Midfight));
    assert!((sumo - midfight).abs() < 0.2, "{sumo} {midfight}");
}

#[test]
fn it_measures_its_distance_only_in_some_combos() {
    let steps_back = |seed, pace: f32| {
        let mut brain = Brain::new(Mode::Midfight, HALF, seed);
        let mut view = view(0, pace * 60.0, 0.0);
        view.rival[2] = view.position[2] + 3.2;
        for _ in 0..60 {
            brain.think(&view);
            view.position[2] -= pace;
            view.rival[2] -= pace;
        }
        brain.has_hit();
        let keys = [(); 10].map(|()| {
            view.rival[2] -= pace;
            brain.think(&view).steering.forward
        });
        keys.contains(&-1.0)
    };
    let count = |pace| (0..SEEDS).filter(|seed| steps_back(*seed, pace)).count();
    assert!(count(0.25) > 20);
    assert!((10..35).contains(&count(-0.2)), "{}", count(-0.2));
}

#[test]
fn in_midfight_no_key_changes_faster_than_a_hand_can() {
    for seed in 0..SEEDS {
        let mut held = 3;
        let mut was = None;
        for (tick, keys) in trades(Mode::Midfight, seed) {
            let forward = keys.steering.forward;
            if was.is_some_and(|was| was != forward) {
                assert!(held >= 3 || tick % 22 <= 2, "{seed} {tick}");
                held = 0;
            }
            held += 1;
            was = Some(forward);
        }
    }
}

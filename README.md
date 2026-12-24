# xo-bots

A practice arena for [`xo`](https://github.com/iqox/xo) servers, written as a module.

## What It Does

- Builds a walled arena of 49 by 49 blocks when the server starts, and keeps it loaded.
- Adds the command `/bots`, which anyone may use:
  - `/bots sumo` enters with golden boots and no weapon. Hits push without damage.
  - `/bots midfight` enters with a diamond sword and diamond armour. Each hit takes a quarter of a heart.
  - `/bots leave` returns the player to where they were, with their own items.
- Has no critical hits. Whoever loses all their health returns to their side at once, without a death screen, and both players get their kit and health back.
- Gives each player a rival with the name Vantorio above the head and in the chat (`Bot` in the player list), controlled by the module. It fights with nobody else, and leaves with its player.
- Lets players hurt each other only when they practice the same mode, and stops them from breaking, placing, or dropping anything.

## How Vantorio Plays

It only presses keys, moves the camera, and clicks, like a player: `xo` moves it and checks its hits. It sees its player, and feels a hit, two ticks late.

- **Movement:** it varies its approaches, keeps its distance with W and S, strafes, and pins its rival against walls.
- **Combos:** each combo has one style, such as strafing, circling, or letting the rival fall. In sumo, it also shows off with 360s and flicks.
- **Spacing:** in midfight, it learns how its rival walks and, at the start of about half of its combos, steps back or forward to be at the right distance when it can hit again. The other combos depend only on its styles. It holds each movement key for at least three ticks, as a hand does, except to walk on after a hit.
- **Trades:** in midfight, after two even trades in a row, it often tries to confuse its rival: it cuts back, waits for the first hit, fakes an entry, circles, or misses on purpose. It never uses the same trick twice in a row.
- **Under pressure:** it answers combos with jump resets and leaves walls. In midfight, it may also run away.
- **Learning:** it plays what works more often, and what fails less often. It reads jump resets, where its rival looks, and, in midfight, the health of both.
- **Manners:** it waits for idle players at a distance. In sumo, it lets its rival leave the wall after a while.

`Brain` is public and has no input or output of its own: it takes a `View` and returns the `Keys` of one tick. With equal seeds and views, it plays the same.

## Using It

Copy this folder into `modules`, in the folder of [`xo`](https://github.com/iqox/xo), and start the server as always:

```sh
git clone https://github.com/iqox/xo-bots modules/xo-bots
cargo run --release
```

It works in the main world. To put it in another one, write its name in `xo.toml`:

```toml
[[worlds]]
name = "arena"
modules = ["xo-bots"]
```

A server of your own can install it in its code, with `Modules::default().with(Bots::default)`.

`Bots::default` builds the arena far from spawn, at `10000, 100, 10000`. It replaces the blocks that are there. Choose another place with `Bots::at(Arena::at([x, y, z]))`, where `y` is the height of the feet.

## Limits

- The module turns on combat for its whole world, because each world has a single set of combat rules. Players outside the arena can hurt each other unless another module prevents it.
- All players share one arena.
- Vantorio has a single level, and forgets what it learned when its player disconnects.

## Development

Run these in `modules/xo-bots`. `cargo run --release --example server` starts a server that only has this module.

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

The tests run against a real `xo` level with simulated players, without opening the game.

## License

[MIT](LICENSE)

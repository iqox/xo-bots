# xo-bots

A practice arena for [`xo`](https://github.com/iqox/xo) servers, written as a WebAssembly plugin.

## What It Does

- Builds a walled arena of 49 by 49 blocks the first time someone uses `/bots`.
- Adds the command `/bots`, which anyone may use:
  - `/bots sumo` enters with golden boots and no weapon. Hits push without damage.
  - `/bots midfight` enters with a diamond sword and diamond armour. Each hit takes a quarter of a heart.
  - `/bots leave` returns the player to where they were, with their own items.
- Has no critical hits. Whoever loses all their health returns to their side at once, without a death screen, and both players get their kit and health back.
- Gives each player a rival with the name Vantorio above the head and in the chat (`Bot` in the player list), controlled by the plugin. It fights with nobody else, and leaves with its player.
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

Download `xo_bots.wasm` from the [latest release](https://github.com/iqox/xo-bots/releases/latest) into the `plugins` folder of your `xo` server, next to `config.toml`. It needs [`xo` v0.3.0](https://github.com/iqox/xo/releases) or newer. Start the server, or run `/reload` if it is already open.

To build it yourself, clone this repository into `modules`, in the folder of `xo`:

```sh
rustup target add wasm32-wasip1
git clone https://github.com/iqox/xo-bots modules/xo-bots
cargo build --release --target wasm32-wasip1 --manifest-path modules/xo-bots/Cargo.toml
```

The plugin is `modules/xo-bots/target/wasm32-wasip1/release/xo_bots.wasm`.

It works in every world. The first `/bots` in a world builds its arena and turns on combat there.

The arena is far from spawn, at `10000, 100, 10000`. It replaces the blocks that are there. To choose another place, change `Arena::default` in `src/arena.rs`, where `y` is the height of the feet.

## Limits

- The first `/bots` turns on combat for that whole world, because each world has a single set of combat rules. Players outside the arena can hurt each other unless another plugin prevents it.
- All players in a world share one arena.
- Vantorio has a single level, and forgets what it learned when its player disconnects.

## Development

Run these in `modules/xo-bots`:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

The tests run against a real `xo` level with simulated players, without opening the game.

## License

[MIT](LICENSE)

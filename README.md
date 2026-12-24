# NexEvolution

A god game about evolution. Cells with working organelles live, hunt, divide and die in a glowing drop of water, simulated entirely on the graphics card.

## What is here

- `game/`: the game. So far: living cells with 12 organelles, a food chain and a closed cycle of matter.
- `speed-test/`: the early test of how many creatures a graphics card can handle.

## Run the game

```
cargo run --release -p nexevolution
```

| Control | What it does |
|---|---|
| Scroll | Zoom toward the mouse |
| Drag | Move around |
| Click a cell | Look inside it |
| F | Follow the chosen cell |
| Space | Pause |
| F11 | Full screen on or off |
| Esc | Menu |

Options: `--cells 100000`, `--one-cell`, `--seed 1`, `--windowed`, and `--start` to skip the menu.

## How the world works

- Matter is counted in whole atoms. Carbon, nitrogen, and oxygen plus carbon dioxide never change in total, and the game checks this as it runs.
- Energy comes only from light, through chloroplasts, and is lost as cells live.
- Each cell decides through its own network of 32 chemical signals and 128 links.
- Hungry cells rest in a cyst until food returns.

## Check it

```
cargo test --release -p nexevolution
```

To run a world without a window and record how life does, for example for an hour:

```
cargo run --release -p nexevolution -- --soak 60 --cells 100000 --out result.txt
```

To measure the frame rate for 30 seconds:

```
cargo run --release -p nexevolution -- --bench 30 --cells 200000 --out speed.txt
```

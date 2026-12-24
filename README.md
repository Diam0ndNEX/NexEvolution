# NexEvolution

A god game about evolution. Cells with working organelles live, hunt, divide and die in a glowing sea, simulated entirely on the graphics card.

## What is here

- `game/`: the game. So far: cells with 24 organelles and a full inner chemistry, a food chain, and seas with six kinds of areas.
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

Speeds go from 1x to 100x. Turbo runs as fast as the graphics card can and draws only 5 pictures a second.

The game is in English and German. A world saves itself every two minutes and when you leave it, and Rewind goes back to a saved moment. Saves are in `%LOCALAPPDATA%\NexEvolution`. After turbo or a longer break, a recap shows what you missed.

Options: `--cells 100000`, `--one-cell`, `--early` for simple first cells, `--seed 1`, `--areas +?-+??` (yes, random or no for each area, in the order of the menu), `--speed 16` (0 is turbo), `--mutation 0.3` (0 to 1), `--windowed`, and `--start` to skip the menu.

## How the world works

- Matter is counted in whole atoms. Carbon, nitrogen, phosphorus, sodium, potassium, and oxygen plus carbon dioxide never change in total, and the game checks this as it runs.
- Each cell tracks 22 substances. Osmosis, ion pumps and voltage, breathing, fermentation, photosynthesis, DNA to RNA to protein, folding, vesicles and recycling move them around.
- Amounts are tracked, not single molecules: that would take days for one cell.
- Fast speeds use longer steps, each standing for up to 8 normal ones.
- Energy comes from light and from hot vents, and is lost as cells live.
- Each cell decides through its own network of 32 chemical signals and 128 links.
- Hungry cells rest in a cyst until food returns.
- Every cell has its own genes: how much of each organelle it builds, its size, diet, colour and control network. Copying mistakes change them at division, and there is no goal or score.
- A cell whose genes drift too far from its species starts a new one. The family tree shows them all.
- Very rarely a swallowed cell lives on inside its eater, as mitochondria and chloroplasts once did.

## Check it

```
cargo test --release -p nexevolution
```

To run a world without a window and record how life does, for example for an hour:

```
cargo run --release -p nexevolution -- --soak 60 --cells 100000 --stride 8 --out result.txt
```

To search for a steadier food chain for 15 minutes, use `--tune 15 --cells 20000 --stride 6 --out tune.txt`.

To measure the frame rate for 30 seconds:

```
cargo run --release -p nexevolution -- --bench 30 --cells 200000 --out speed.txt
```

To take pictures without a window (single cells, a division, and a living world at four zooms), or only those whose name contains a word:

```
cargo run --release -p nexevolution -- --pictures shots --only grazer --size 1920x1200
```

`--only cost --cells 160000` measures how long the card takes to draw a full world at each zoom instead.

## How cells are drawn

- Smaller than 3 pixels: a glowing dot. Up to 15 pixels: a lit body with a soft light for each large part. Above that: every part.
- `cull.wgsl` sorts cells into these three lists. For near cells it also arranges the parts so that they don't overlap, and notes which parts reach which tile of the cell, so each pixel only draws what is there.
- `cells.wgsl` holds the look. Parts have the same colours in every species, and the body has the colour of its species.

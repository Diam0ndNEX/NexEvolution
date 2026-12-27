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
| Drag or arrow keys | Move around |
| Click a cell | Choose it. The buttons around it follow, feed, heal, divide, change it, or lead inside and to its senses |
| Double click a cell, or Enter | Look inside it: its life, body, brain and genes |
| G, V | Change the genes of the chosen cell, see the sea with its senses |
| 1 to 5 | Powers, life, story, view, camera |
| / | Find anything: species, powers, maps, parts, genes, pages |
| Z | Take back the last stroke on the ground, or the last new genes |
| Right-click | See what the water is like there, with tools around it |
| Click with a brush | Heal, divide, remove or add the cells in the ring; hold to keep healing or removing |
| Scroll with a brush | Change the size of the ring |
| F | Follow the chosen cell |
| H | Go through the heat maps |
| E | Show the food in the water, or keep the sea clear |
| Space | Pause |
| Tab | Hide or show the menus |
| P | Take a picture |
| N | Open the newspaper, and close it again |
| S | Search the library of species |
| M | Sound on or off |
| B | Mark the chosen cell, or this place |
| C | Documentary: the camera finds something worth filming |
| R | Film what you see (up to a minute), and stop filming |
| L | Next microscope: living light, stained, dark field, x-ray |
| F11 | Full screen on or off |
| Esc | Put the brush away, back, or to the menu |

Speeds go from 1x to 100x, with 0.1x and 0.5x as slow motion for hunts and divisions. Turbo runs as fast as the graphics card can and draws only 5 pictures a second.

The game is in English and German, and its menus come in three sizes. A world saves itself every two minutes and when you leave it. The colored layers at the bottom are its history: click them to see an earlier moment and go back to it. "Run until" runs fast until the next morning, a new species, an extinction or something else, and then slows down. Saves are in `%LOCALAPPDATA%\NexEvolution`. After turbo or a longer break, a recap shows what you missed.

The powers are on the left, around the mouse and around each cell: heal, divide, copy, remove, and change its genes. "Change" starts from ideas such as a hunter or a fortress, has every gene as a slider, and labels around the cell that can be pulled while the cell shows how it will look. The new genes go to one cell or to its whole species. A cell with new genes rebuilds itself as its old parts wear out, and a big change starts a new species. Added cells bring their own matter, so the count of atoms starts anew from there. The gene bank keeps saved genes for all worlds, in `genes.txt` beside the saves, and can bring back every species of a world, also after all life died.

Food is easy to see: sugar as soft green clouds, dead matter as golden crumbs that sink, oxygen as bubbles rising from plants, dead cells falling to pieces, and prey inside its eater until it is digested. E keeps the sea clear.

The 28 heat maps come in four groups: life (plants, grazers, hunters, viruses, food, scraps, alarm smell), sea and air (currents, wind, warmth, light, harsh light, salt, sourness, pressure), gases (oxygen, carbon dioxide, methane, sulfide), and salts and metals (ammonium, nitrate, phosphate, potassium, iron, rust, chalk, silica, acids and alcohol). A line under each says what it means for cells. Currents and wind also show arrows, and gases show in the sky too.

A narrator tells what happens in short lines, such as a new way of life appearing for the first time, written or also spoken with the voice of Windows; the settings turn it off. The first time you play, eight hints show how to move, look inside a cell and use your powers.

Each world has a newspaper, "The Daily Cell". A new issue comes out every season (9 minutes of world time) and tells the biggest events as a funny front page: who died out, who moved in, who ate whom. The arrows lead to older issues, a click on a story opens the species in the field book, and an issue can be saved as a picture.

"Statistics" in the field book shows how the world changes: living cells, births and deaths, what cells die of, every way of life, average bodies, air and water. All charts share one time line with the discoveries on it, for the whole time or the last 15 minutes. A new number needs one line in `cards` and one in `measured` of `ledger.rs`.

The field book has a library of all species, living and extinct. Click what a species should have (a click with the right button picks what it should not have), or type it, as in "green hunters with spikes" or "fast grazers without a nucleus". Favorites and your own collections are saved with the world. "Show in the world" lets the matching cells shine in the sea while all others fade, and leads you to them. Each species also shows its close family, and doubles that found the same solution without being related. "Parts" tells who came up with each organelle or weapon and how it spread, and the album has a place for every way of life and type of cell, dark until it first evolves.

The moon beside the speeds starts an overnight run: the world runs at full speed while you sleep, behind a dark, silent screen, until you wake up or for 4 to 10 hours. The PC stays awake as long as it is plugged in, and a laptop has to stay open. In the morning, a film of about half a minute shows the sea through the night, how the largest families changed, what your pet did, who is new and who died out. It can be saved as a video, and seen again from the same page until the next night.

Every new world has a code of 12 letters and numbers at the top right (17 if you picked the organelles yourself). Someone who types it gets the same map and the same first cells. The gene bank saves a cell as a small `.nexcell` file in `Documents\NexEvolution`. To use a cell from someone else, put its file there or drop it onto the window.

"As wallpaper" in Your worlds sends a world behind the icons of the Windows desktop, on the main screen. The game closes, and the world lives on at normal speed with a slow camera. It rests while a window fills the screen, while the PC is locked, and while battery saver is on. Start the game to bring it back.

The settings also have two sets of colors for colour-blind players, one for red and green and one for blue and yellow. Cells then have the color of their kind instead of their species.

Options: `--cells 100000`, `--planet 3` (0 to 6), `--sea large` (small, large, huge), `--one-cell`, `--early` for simple first cells, `--seed 1`, `--areas +?-+??` (yes, random or no for each area, in the order of the menu), `--lands ????????` for the eight landmarks in the same way, `--form broad` (grand, broad, endless or abyss), `--wild 2` (0 nothing to 3 wild), `--classic` for the seas of older versions, `--speed 16` (0 is turbo), `--mutation 0.3` (0 to 1), `--windowed`, and `--start` to skip the menu.

## How the world works

- Matter is counted in whole atoms. Carbon, nitrogen, phosphorus, sodium, potassium, and oxygen plus carbon dioxide never change in total, and the game checks this as it runs.
- Each cell tracks 22 substances. Osmosis, ion pumps and voltage, breathing, fermentation, photosynthesis, DNA to RNA to protein, folding, vesicles and recycling move them around.
- Amounts are tracked, not single molecules: that would take days for one cell.
- Fast speeds use longer steps, each standing for up to 8 normal ones.
- Energy comes from light and from hot vents, and is lost as cells live. Large bodies need less of it for each part (Kleiber's law).
- Sulfide, ammonium and dissolved iron hold little energy, so cells that live from them use up much of it (`FUEL` in life.wgsl) and crowd where it comes from. Oxygen uses up sulfide as well, so this way of life is strongest at vents, in the deep and in young seas.
- Whoever makes its own food and has a mouth as well is worse at both, and a large one also grows more slowly (`torn` in life.wgsl). Whether a cell counts as plant, eater or simple follows from its parts: an eater has twice as much mouth as food makers. `settle` in life.wgsl and `Genes::tidy` have the same rule.
- Bites work by degrees: a mouth just strong enough often slips, so each bit of bite or defence counts and none makes a cell safe.
- Genes are lost more easily than won, also those for living from light or sulfide, so an eater can stop being green.
- A starving cell shuts itself into a cyst before the water bursts it.
- Every ability takes up ribosomes that could build the body, and many together slow a cell more than each by itself (`load` in life.wgsl and `body.rs`). So nobody can have everything.
- Whoever eats plants and animals is half as good at each (`diet` in base.wgsl). If that cost less, all hunters would turn into eaters of everything within an hour.
- Every ten minutes spores can hatch if a kind has nearly died out (`hatch` in world.rs). They take their atoms out of the water. Spores of other seas only come to a sea that once had that kind, so a young one has to find its own way, and eaters that find nothing to eat don't get going.
- Nothing stays in rock: what gets into a patch that counts as rock seeps out again, or old worlds would slowly lose their food. Plumes carry iron up from the seabed, and sunlight turns rust back into iron.
- A day lasts 3 minutes and a year 12 days. Nights are dark and summers are warmer, so chemistry runs faster. On average the sea gets as much light and warmth as without them. `Sky` in `world.rs` works both out.
- Red light fades within the shallows and blue light reaches deep, so purple and red plants do better further down and green ones near the surface.
- Harsh light just under the surface burns cells by day and breaks their DNA. A cell wall or a cyst protects.
- Plants grow and build by day, wait for the night to divide, and suffer in the glare of noon. Tides stir the water twice as hard as they once did, and more cells mix their genes at full moon (`moonlit`).
- Inside a cell the parts that work hardest wear out first, proteins fold wrongly in heat and cold, and what is broken clumps together. At a division one daughter keeps most of it.
- Dead matter sinks as it dissolves, which feeds the deep.
- Each cell decides through its own network of 29 senses, 16 signals of its own and 128 links. Besides swimming, turning and eating it can stretch, change its smell, flash, sink or float, grip, grow, rest and divide on its own decision.
- Genes can be switched: a cell builds more or less of one organelle while a signal is high or low. Every cell has room for three such switches, and they evolve.
- Every kind of life is made for some warmth. Too much heat unfolds its proteins, too much cold stiffens its membrane, and helper proteins widen the range. Each organelle has a best warmth of its own, the top of the sea is much warmer than the deep, and one end of the world colder than the other. A daughter is made a bit more for the warmth her mother lived in.
- Cells can evolve darts, venom, antidote, snap muscles and an alarm light. Darts cost protein, venom numbs whoever bites, and a jolt of calcium sets all of them off.
- Genes also set the body: long, bent or with three to five arms, a chalk shell, floats, sunscreen, a stalk to hold on and filter food with, and where the tail sits. Shape changes how a cell swims, turns, feeds and protects itself.
- Nothing is forbidden: taste, size, bite and skin decide who eats whom, so there are mixed eaters, hunters that eat hunters, green cells that hunt, and cannibals. Each cell remembers for a few minutes what it lived from (`food_a`, `food_b`), and `groups.rs` turns that into the name of a way of life. The four kinds (`Genes::kind`) are only for colors, counts and old saves.
- Founders drift, float, crawl, or swim with cilia or flagella (`moves` in species.rs). In a world of simple cells everyone starts out drifting.
- Anyone can become prey, except to its own species: size, bite, skin and taste decide who eats whom.
- Harsh light and peroxide break DNA. Repair costs energy, and a cell that divides before it is done makes more copying mistakes.
- Hungry cells rest in a cyst until food returns.
- Every cell has its own genes: how much of each organelle it builds, its size, diet, colour and control network. Copying mistakes change them at division, and there is no goal or score.
- A cell whose genes drift too far from its species starts a new one. The family tree shows them all.
- Mitochondria and chloroplasts only come from a living guest that was swallowed or crept in (`move_in` in life.wgsl), never from a mutation. All other parts can evolve step by step.
- Four more parts began as guests (`guest` and `nitro` in the genes). Nitroplasts come from a guest that lives from the nitrogen of the air, chromatophores from one in three green guests. Hydrogenosomes and mitosomes are mitochondria that changed: the first work without oxygen, the second are tiny leftovers, and there is no way back from them.
- More parts need more DNA, which costs matter and time to copy. Cells without a nucleus stay small and fast, and pick up genes from their neighbors. A nucleus protects the DNA and makes room for more parts.
- Besides swallowing, cells can pierce others, burst them with poison, bite off pieces, hunt in groups or digest scraps outside their body. Walls are made of cellulose, bacterial mesh, chitin or glass, and each needs its own enzymes. Membranes can be soft, stiff, double or slimy.
- New things begin with a gene that is copied by mistake (`vary` in life.wgsl): the cell then owns two versions of a part, and the copy changes. `parts.rs` lists all versions, such as whip and wave tails, a cup eye, armor, several nuclei, thrifty mitochondria, or breathing nitrate.
- Living together: cells of different species that both carry the gene for it dock when they touch (`pact` in the genes, `trade_with_partner` in life.wgsl). Each hands over what it has plenty of, plants mostly sugar and animals ammonium, and they hardly ever eat each other. Cheaters that only take get less from those that remember them.
- Cells that ferment leave acids and alcohol behind, which harm them in large amounts and feed others. Dead walls leave tough fibers that only some can digest.
- Black vents are hot and full of sulfide. White ones are mild, and the rock under them makes simple food for microbes. Water and the smallest cells get into crumbly rock, where nobody big can follow. Rock full of minerals breaks down dead matter faster.
- Each species has its own smell (`odor`). Relatives can find each other by it, and prey that smells like its hunter often gets away.
- Viruses drift in the water (channel 18) and only fit cells whose skin mark (`ill.x`) is like their own. They multiply inside a cell until it bursts, or sleep in its DNA. Cutting enzymes destroy them, and a cell can remember the last one. New viruses begin as jumping genes that break free, so crowded species get ill most often. The strain also says which of six families a virus belongs to (`sick.rs` and `family` in common.wgsl), and each family makes its host ill in its own way.
- Under stress, cells with the gene for it mix their genes with those of a relative before they divide (`cross_over`).

- Brains have senses, 12 thoughts and deeds, with up to 128 links that learn from what does the cell good. A link from a thought to itself makes it last, up to about a minute, and how fast links learn is a gene (`lodge.y`). Children get links of both parents, and a mutation can copy a whole thought (`copy_thought`). Eyes tell whether prey or an enemy is near and on which side.
- Salt, the weight of the deep and thick cold water wear on cells that are not made for them. Glass walls need silica from the water. Small cells with the gene for it live as parasites inside larger ones, relatives stick together in slime mats, and the attacked can warn with a smell.
- `pick.rs` compares the genes of those that divide with those that die, and `race.rs` lets the cells of today live beside their first ancestor. The page "Evolution" in the field book shows both.
- `why.rs` tells what is good and bad about each gene and part, and `real.rs` adds the warmth it works best in and a fact from real life. A test makes sure that nothing is left out.

## How the sea is made and how it changes

- `land.rs` makes the seas of new worlds: regions side by side with a floor of their own, and eight landmarks (basins behind mountains, floating islands, a trench, a hidden sea, glowing caves, a volcano, a coral maze, pillars and arches). A new world has all of them unless the player says otherwise. `map.rs` still has the seas of older worlds and codes (`classic`), and a test keeps them exactly as they were.
- The same choices and seed must always lead to the same sea, so a change in `land.rs` also changes what the world codes of today lead to.
- `nature.rs` has everything that happens by itself: storms, rain, the moon and tides, eclipses, ice that moves, eruptions, hot vents that go out and open elsewhere, earthquakes that close and open ways between basins, ice ages and meteors. All of it follows from the seed and the age, so nothing about it is saved, and a world that goes back in time meets the same weather again.
- Storms throw cells and spores into the air (`spray`), and they rain down elsewhere.
- A sea has one of four sizes (`Size` in map.rs). The larger ones have a sunny part above and a large, dark, poor deep below. Hardly any stream crosses the border between them (`border` in `hill`), so the sunny water stays rich, and the deep is worked out in only one of four steps with four times as much time (`asleep` in water.wgsl). `depth_of` gives the depth that light, wind and waves go by, which is the same in every size. The first cells start together in the sunniest part (`home` in world.rs), because in the whole sea grazers would starve before they find a plant.
- Smaller changes follow from the same clock: rafts of pumice and icebergs that carry cells, landslides under water, brine icicles, a magnetic field that flips, a reactor in the ore, and dust of meteors that feeds the sea. Cells that digest outside their body can dig into chalk, and the ground keeps the holes.
- The sea also has mud that settles on calm ground, cold seeps with methane, dead giants that sink and feed the deep, reefs that grow from shells, a lagoon with tide pools, and a river. `fossils.rs` puts species that died out into the rock, older ones deeper.
- A new world can lie on another planet (`planet.rs`): there are 15, from an ice moon and a red sun that never moves to the Wanderer, which has no sun at all, so that nearly only life from chemicals lasts there. It changes light, warmth, air, tides, storms and what the sky looks like.
- The player can call up events (`Nature::call`). Calls are kept as events of the tree of life with codes from `CALL_STORM` on, so a saved world remembers them.
- `atlas.rs` names every place of a sea and measures it, `app/atlas.rs` draws the pages, and `census.wgsl` tastes the water of 64 by 16 fields for it. The almanac in `app/nature.rs` tells what the sky and the sea will do next.
- `World::base` is the ground as it was made and as the player shaped it. `nature::lay` puts vents, ice, lava and light on top of it, on a thread of its own, whenever something has moved.
- Events of the sea are in `Tree::events` like all others, but hold a place instead of a species: use `Event::line` and `Event::at`, never `species` directly. `app/nature.rs` has their words.
- `--pictures DIR --only maps` draws every heat map, and `--only nature` shows each kind of weather at its strongest. `--only naturestorm` shows only that one.

## Check it

```
cargo test --release -p nexevolution
```

To run a world without a window and record how life does, for example for an hour:

```
cargo run --release -p nexevolution -- --soak 60 --cells 100000 --stride 8 --out result.txt
```

`--weigh 10,8,6` finds out what each gene is worth: it lets a world grow for 10 minutes, gives every cell one change by lot, and counts after 8 more minutes how many descendants each change has, against cells without one. It does so in 6 worlds. The "nothing" rows show how large luck is. Use it after every change of costs or benefits: a gene far above 2 in all ways of life is too good.

`--weigh 10,8,8 --only brain` does the same with each sense and wish of the brain, and `--only "size x1.4,+spikes"` with a few genes. `--worlds 30` lets a world of each planet, shape, size and kind of weather grow for 30 minutes, and `--powers 20` tries every brush, power and event on the same world.

`--soak` ends with what lives, what it died of, what holds each kind back, and what the water holds at each depth. With `--from FILE` it goes on from a copy of a saved world, without changing the file. Add `--only sow` to let fresh cells hatch in it, or `--only swap` to put them in the place of all others: that tells whether the water or the genes keep an old world from recovering.

To search for a steadier food chain for 15 minutes, use `--tune 15 --cells 20000 --stride 6 --out tune.txt`.

To measure the frame rate for 30 seconds:

```
cargo run --release -p nexevolution -- --bench 30 --cells 200000 --out speed.txt
```

To take pictures without a window (single cells, a division, and a living world at four zooms), or only those whose name contains a word:

```
cargo run --release -p nexevolution -- --pictures shots --only grazer --size 1920x1200
```

`--only sky` shows the sky through a day, over ice and open water, with and without oxygen.

`--only cost --cells 160000` measures how long the card takes to draw a full world at each zoom instead.

To save short examples of the music and the water as sound files:

```
cargo run --release -p nexevolution -- --sounds folder
```

To walk through every menu in both languages and save a picture of each screen (this needs a screen, and keeps its worlds in that folder, away from yours):

```
cargo run --release -p nexevolution -- --tour screens --size 1600x1000 --cells 20000
```

With `--only book,camera` it only saves the screens whose names contain one of these words. `--warm 5000` gives the world more time first.

## How the chemistry of the sea works

- Every patch of water holds 26 numbers (`CHANNELS` in common.wgsl). `flow` in water.wgsl moves them and lets them react. Atoms only change places, and a test counts them.
- The simulation is three shaders over the same buffers: `water.wgsl` (how the water moves), `decide.wgsl` (the brains) and `life.wgsl` (everything else). All start with `common.wgsl` and `base.wgsl`. Only `life.wgsl` changes water through atomics, which the card can't remember in its cache. The other two read it plainly, which made the water more than twice as fast on the RTX 5060. Each side of the water is read while the other one is written, and the sleeping deep has a side of its own (`water_side`, `water_start`), so that nobody has to copy it.
- Lists that are read at a changing place are slow as variables of a shader. `decide.wgsl` keeps the senses and sums of 64 cells in shared memory (`var<workgroup>`) instead.
- Nitrogen goes around: rot leaves ammonium, microbes too small to show turn it into nitrate where there is oxygen and little light, and others breathe the nitrate where oxygen is gone, which sends its nitrogen into the air. Lightning brings some back as nitrate.
- Methane comes from acids in foul water and from white vents. It rises, burns where it meets oxygen, and warms the sea from the air, as carbon dioxide does.
- Iron stays dissolved only where oxygen is rare. Elsewhere it rusts and sinks. Foul water, black vents and sunlight dissolve the rust again.
- Empty shells become chalk on the seabed, which sour water dissolves. Much carbon dioxide makes water sour, and shells grow less there.
- The air is mostly nitrogen, with about a fifth oxygen in a green world. The sea holds fifty times as much carbon dioxide as the air, but only two and a half times as much oxygen, so the deep runs low on it. Rot uses oxygen up, faster in warm water. Worlds from before this rule get the new air when they are opened (`fresh_air` in world.rs).
- Oxygen in the air holds back harsh light. Cold water takes up more gas. Salt is heavy and stays in its pools, and no oxygen gets into them.
- Four genes live from this: eating methane, living from ammonium, living from iron, and making methane. Plants and simple cells take up nitrate as well as ammonium. Too much ammonium poisons, and rust clogs the filters of cells that filter their food.
- Both sides of a border between two patches must work out the same shares (`ends`), or matter appears from nothing or stripes grow. All shares of a patch together must stay below 65536.
- Salts and flakes move only in every second step, half of them in each, to save time (`SLOW`).
- The wind (`wind` in nature.rs) pushes the top of the sea and brings up food from the deep. In some years it is lazy, and the sea goes hungry.

## How cells are drawn

- Smaller than 3 pixels: a glowing dot. Up to 15 pixels: a lit body with a soft light for each large part. Above that: every part.
- `cull.wgsl` sorts cells into these three lists. For near cells it also arranges the parts so that they don't overlap, and notes which parts reach which tile of the cell, so each pixel only draws what is there.
- `relief.wgsl` turns the ground from squares into rounded shapes, a sixteenth of the sea for each picture: where rock is, how much of it is around, and where light, heat, ice and the kinds of rock lie. `water_fs` in `draw.wgsl` reads that from textures, gives the rock its light and shade, and draws the haze, the sunbeams and the dust in the water. Soft noise (`cloud`) comes from a texture too.
- `sky.wgsl` draws the air above the sea and its weather, as high as 0.3 times its depth. It is only a picture: cells can't leave the water. The ice is as thick as the map says, and a part of it rises above the surface. The sky turns from an orange haze to blue with the oxygen in the air, and `storm` in `Camera` darkens it.
- `cells.wgsl` holds the look. Parts have the same colours in every species, and the body has the colour of its species.

## How the sound is made

- There are no recordings: `game/src/sound/` makes everything while it plays.
- `music.rs`: each kind of life has its own part, such as the harp for plants, wood for grazers, the cello for hunters and glass for simple cells. More cells and species make the music fuller, and a loss thins it out for a while. Each world has a tune of its own, from its seed. Night makes it quieter and darker, and drums join when hunters take over.
- `places.rs` has the chords, pace and instruments of each part of the sea, and the song of the menus. The music changes at the end of a chord, once the camera has been in a new place for 5 seconds.
- `water.rs`: swallowing, dividing, swimming, vents, bubbles and storms, louder the closer the camera is. It also has the sounds of single places, such as cracking ice or drops in caves.
- `taps.rs` answers the player: buttons, pause and the powers. Its notes come from the chord that is playing.
- `ears.rs` and `ears.wgsl` look at the cells in view 15 times a second, beside the steps of the world, and find those that swallowed something or divided. They also find out how much swims there, and which part of the sea it is.
- `mood.rs` turns the counts of a world into how the music feels.
- Storms, eruptions and earthquakes are all heard through `storm` in `hear()` in `game/src/app/hear.rs`.
- Sound only comes out on Windows. Builds for other systems are silent, so they need no sound library.

## How the watching tools work

- `tale.rs` remembers the lives of the cells you click, who ate whom, and why species died out. The card writes these notes behind the counts in the `stats` buffer (see `log_it` in `life.wgsl`), and `stats()` reads them.
- `census.wgsl` looks at every cell about once a second, outside the steps, a quarter of the cells at a time. It finds the largest, fastest, oldest and so on, and where a species lives.
- `app/book.rs` is the field book, `app/portrait.rs` draws the living portraits, and `app/marks.rs` keeps the marks and follows the chosen cell.
- `app/camera.rs` has the documentary, films and time-lapse. `film.rs` writes the videos (H.264 with the `openh264` crate, which compiles its own C++ code). The looks of the microscopes are versions of `finish` in `post.wgsl`.
- `hall.rs` keeps records and discoveries, of each world in its `.tale` and of all worlds in `book.json` beside the saves. A new discovery needs a number at the end of `check`, and its words in `discovery` in `app/annals.rs`.
- `library.rs` has everything that species can be searched by, as one list of traits (`traits()`). The search, the categories, the tags, the parts and the album all follow it, so a new trait needs only an entry there and its German text in `lang.rs`; ways of life, foods, areas and organelles come from their own tables. `app/library.rs` has the pages. The light in the sea is `spot` and `lit` in the camera (`parts.wgsl`), one bit for each species.
- `app/cinema.rs` has the evolution film and the poster of a species. Both are drawn a second time without buttons when they are saved (`print_pages` in `app/camera.rs`). While a film is saved, its clock follows the pictures, so a slow computer only takes longer.
- `app/pet.rs` is the pet: a cell that the player has adopted. The card itself enters its children behind the watched cells (`CHILD` in `life.wgsl`), so that none is missed at high speed.
- `app/sense.rs` shows the world as one cell senses it (V on a cell's page). The picture is the pass `senses` in `post.wgsl`, and it only gets what reaches the brain.
- `app/bets.rs` is the page of predictions. `Bet` in `tale.rs` counts the families and decides who won.
- The notes are saved next to each saved moment as `.tale`. Without that file a world still opens, only its stories are gone.

## How the newspaper works

- `paper.rs` writes an issue from what the game remembers anyway: the family tree, the counts, records, discoveries, meals and watched cells. Nothing extra is saved, so older worlds have old issues too, and going back in time also turns the paper back.
- Each story has a weight. The heaviest is the headline, and `app/press.rs` fills the columns with the others as long as there is room.
- The numbers and names are always true, only the comments are invented. A new kind of story needs an entry in `write`, and its German text in `lang.rs`.

## How the overnight run works

- `night.rs` remembers a night in `night.json` beside the saves, with up to 48 pictures of the whole sea (`night-N.png`). When there are more, every second one goes, so a night of any length fits.
- `app/night.rs` runs it: turbo, one picture of the screen a second, a save every ten minutes. When the time is up or all life has died, the world is saved and waits.
- The film is drawn from the pictures and the family tree each time, so it always fits the language and the window.

## How the menus are made

- `game/src/ui/` has the pieces: fonts, colors, icons, buttons, gauges and the history layers. `game/src/app/` has one file per screen.
- The bright colors always mean plants, grazers, hunters and simple cells. A button only appears once it works.
- `drops.rs` draws a world as a round drop of water: the left and right edges meet, the surface is outside and the seabed is in the middle.
- The menu cell is a real cell of the game, drawn by the same shaders.
- The four colors come from `ui/palette.rs`, and a test simulates colour blindness to check that they stay easy to tell apart.
- `narrator.rs` chooses what is worth a line and keeps quiet in between, `voice.rs` speaks it, and `app/story.rs` shows it together with the hints.
- `share.rs` makes the codes of worlds and the files of cells. A code has a version number, so old codes keep working when worlds get new choices.
- `wallpaper.rs` finds the place behind the icons, and `app/desk.rs` runs the world there. `--wallpaper <folder of a world>` starts it directly, and `--through dx12` or `--through vulkan` picks the way to the card.
- Every text has a German line in `lang.rs`, and a test fails if one is missing.
- The fonts Jost and Barlow Semi Condensed are under the SIL Open Font License, in `game/assets/`.

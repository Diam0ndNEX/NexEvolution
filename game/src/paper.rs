//! The newspaper of a world: once every season, its biggest events as a front page that takes nothing too seriously.
//! The facts are true. They come from the tree of life, the counts and the notes, so old issues can be read at any time.
use crate::{
    app::{book::{cause, changes, tell_moment}, cell::percent, clock},
    hall::{Find, Record},
    lang::{fill, thousands, tr},
    save::Count,
    species::{Dice, Genes},
    tale::{self, unpair, Folk, Life, Pet, Tale, DEATHS, FATES},
    tree::{self, Tree, NONE},
    world::{DAY, STEPS_PER_SECOND, YEAR},
};

/// World seconds between two issues: a season.
pub const SEASON: f64 = DAY * YEAR / 4.0;

/// What the editors know.
pub struct Sources<'a> {
    pub seed: u32,
    pub age: f64,
    pub tree: &'a Tree,
    pub tale: &'a Tale,
    pub history: &'a [Count],
    pub kinds: [u32; 4],
}

/// Who is in the picture.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Face {
    pub genes: Genes,
    pub seed: u32,
}
#[derive(Clone, PartialEq, Debug)]
pub struct Story {
    weight: f32,
    pub head: String,
    pub text: String,
    pub face: Option<Face>,
    pub caption: String,
    /// The species it is about, by its place in the tree of life.
    pub line: Option<usize>,
}
pub struct Paper {
    /// Counted from 0.
    pub issue: u32,
    pub from: f64,
    pub to: f64,
    /// The biggest event first.
    pub stories: Vec<Story>,
    /// Title and text.
    pub ads: [(&'static str, &'static str); 3],
    pub motto: &'static str,
    pub weather: &'static str,
    /// How many cells of each kind there were at the beginning and at the end.
    pub counts: [[u32; 2]; 4],
}

/// The newest issue. The first one is out right away, and each stays the newest until the season after it is over too.
pub fn newest(age: f64) -> u32 {
    ((age / SEASON) as u32).saturating_sub(1)
}

/// The numbers of a species at some time.
fn fates_at(f: &Folk, t: f64, now: bool) -> [u32; FATES] {
    if now {
        return f.fates;
    }
    f.samples.iter().rev().find(|s| s.age <= t).map_or([0; FATES], |s| s.fates)
}
fn count_at(f: &Folk, t: f64) -> u32 {
    f.samples.iter().rev().find(|s| s.age <= t).map_or(0, |s| s.count)
}

struct Desk<'a> {
    s: &'a Sources<'a>,
    from: f64,
    to: f64,
    /// The issue reaches up to the present.
    now: bool,
    dice: Dice,
    /// Species that were eaten up in this issue, so that two of them don't read the same.
    eaten: usize,
    out: Vec<Story>,
}
impl Desk<'_> {
    fn within(&self, age: f64) -> bool {
        age >= self.from && (age < self.to || self.now)
    }
    fn name(&self, line: usize) -> &str {
        self.s.tree.lines.get(line).map_or("?", |l| l.name())
    }
    fn face(&self, line: usize) -> Option<Face> {
        self.s.tree.lines.get(line).map(|l| Face { genes: l.genes, seed: line as u32 + 7 })
    }
    fn any(&mut self, n: usize) -> usize {
        (self.dice.roll() * n as f32) as usize % n
    }
    fn plain(&mut self, weight: f32, head: impl Into<String>, text: impl Into<String>) {
        self.out.push(Story { weight, head: head.into(), text: text.into(), face: None, caption: String::new(), line: None });
    }
    fn about(&mut self, line: usize, weight: f32, head: String, text: String) {
        let name = self.name(line).to_string();
        let gone = self.s.tree.lines.get(line).is_some_and(|l| !l.alive() && l.ended < self.to);
        let caption = if gone {
            fill("{} in better days", &[&name])
        } else {
            match self.any(3) {
                0 => fill("{}, photographed without permission", &[&name]),
                1 => fill("{}, from its better side", &[&name]),
                _ => fill("{}, enlarged for our older readers", &[&name]),
            }
        };
        self.out.push(Story { weight, head, text, face: self.face(line), caption, line: Some(line) });
    }

    /// The first day of a world.
    fn opening(&mut self) {
        let first = self.s.history.first().map_or(self.s.kinds, |h| [h[1], h[2], h[3], h[4]]).iter().sum::<u32>();
        if first <= 1 {
            self.plain(62.0, tr("Sea gets its first resident"), tr("A single cell has moved in. It calls the area quiet, roomy and rather wet. It plans to divide soon, if only for the company."));
        } else {
            self.plain(62.0, tr("New sea opens its doors"), fill("{} cells moved in on the first morning. Most of them praised the water, of which there is plenty. The first complaints about the neighbours arrived at noon.", &[&thousands(first)]));
        }
    }

    fn events(&mut self) {
        let (mut ended, mut stirred) = (false, Vec::new());
        for e in &self.s.tree.events {
            if e.what == tree::LIFE_GONE && e.age < self.from {
                ended = true;
            }
            if !self.within(e.age) {
                continue;
            }
            // Each kind of upheaval is reported once per issue.
            if e.nature() {
                if !stirred.contains(&e.what) {
                    stirred.push(e.what);
                    self.upheaval(e.what);
                }
                continue;
            }
            let n = e.species as usize;
            match e.what {
                tree::LIFE_GONE => self.plain(100.0, tr("Everyone is dead"), tr("The last cell of this sea has died. The editors regret the loss of all their readers. This paper will keep appearing until somebody tells the printer.")),
                tree::JOINED => self.plain(95.0, tr("Dinner moves in"), tr("One cell swallowed another and did not digest it. The guest has settled in and pays its rent in energy. Both call it the best mistake of their lives.")),
                tree::SPECIES_GONE if n < self.s.tree.lines.len() => self.farewell(n),
                // The founders were always there.
                tree::SPECIES_NEW if self.s.tree.real_parent(n).is_some() => self.arrival(n),
                _ => {}
            }
        }
        if ended && self.counts().iter().all(|c| c[1] == 0) {
            self.plain(90.0, tr("Still nobody here"), tr("Another season has passed without any life. Experts would call the silence remarkable, but there are no experts either."));
        }
    }

    /// The sea itself did something.
    fn upheaval(&mut self, what: u32) {
        if let Some((i, h)) = crate::happen::Happen::of(what) {
            // An outbreak makes the news when it arrives.
            if ![crate::happen::PLAGUE, crate::happen::INVADER].iter().any(|i| what == tree::calling(*i)) {
                self.plain(62.0 + i as f32, crate::happen::say(h.head), crate::happen::say(h.news));
            }
            return;
        }
        let (weight, head, text) = match what {
            tree::CALL_STORM => (52.0, tr("Storm arrives on request"), tr("Somebody up there ordered a storm, and it was delivered at once. The sea has been stirred, not shaken. Several cells have asked to be put back where they were.")),
            tree::CALL_QUAKE => (60.0, tr("Ground moved by unknown hand"), tr("A mountain between two basins has been rearranged from above. One way is closed, another one may be open. Maps printed before today are now good for wrapping lunch.")),
            // It makes the news when it arrives.
            tree::CALL_METEOR => return,
            tree::ERUPTION | tree::CALL_ERUPTION => (58.0, tr("Volcano clears its throat"), tr("After a long silence, the volcano has spoken, at length and with its mouth full. The neighbourhood is warmer, richer in minerals and partly buried. House prices are unchanged at zero.")),
            tree::PASS_SHUT => (60.0, tr("Road closed until further notice"), tr("An earthquake has shut the way between two basins. Travellers are asked to wait or to evolve. Families on the other side can no longer be reached and will be a different species when they can.")),
            tree::PASS_OPEN => (60.0, tr("Shortcut opens after earthquake"), tr("The ground shook, and now there is a way where there was a wall. Both sides say they had always wanted to meet the others. Hunters said it a little too quickly.")),
            tree::VENT => (24.0, tr("Hot spring moves without notice"), tr("A hot vent has gone cold and another has opened elsewhere. Regular guests found the kitchen closed and are now looking for the new address.")),
            tree::ICE_AGE | tree::CALL_ICE => (84.0, tr("Winter to last a little longer"), tr("The editors have asked the ice when it plans to leave. It did not answer and grew by another patch. Readers are advised to move towards the middle or to enjoy the dark.")),
            tree::WARM_AGE | tree::CALL_WARM => (70.0, tr("Summer refuses to end"), tr("The ice has gone on holiday and the sea is pleasantly warm. Plants call it progress. Everyone who had just got used to the cold calls it unfair.")),
            tree::AGE_OVER => (40.0, tr("Weather back to normal"), tr("The climate has returned to what older readers remember as normal. There are no older readers.")),
            tree::SLIDE | tree::CALL_SLIDE => (56.0, tr("Hillside moves to the deep"), tr("Without asking the neighbors, a whole slope has moved downhill. The new address lies under mud. Residents who were asleep at the time are said to be sleeping still.")),
            tree::GIANT => (66.0, tr("Free buffet at the bottom"), tr("A guest of remarkable size has come down to stay. Nobody knew them, but everyone wants a piece. The buffet is open until only bones are left.")),
            tree::HATCH => (80.0, tr("Long lost neighbours wake up"), tr("After sleeping in the mud for ages, old acquaintances have hatched. They asked what they had missed, and whether there was still something to eat.")),
            tree::FLIP => (88.0, tr("North and south swap places"), tr("The magnetic poles are changing seats. The sky is beautiful, the sunlight is rude, and more children than usual look nothing like their mothers. Compass owners are asked to be patient.")),
            _ => (98.0, tr("Stone falls from sky"), tr("A large stone has entered the sea without paying. Those who stood below had no comment. The sun is hidden behind dust, and plants are asked to use what they have stored.")),
        };
        self.plain(weight, head, text);
    }

    /// A species died out.
    fn farewell(&mut self, n: usize) {
        let l = &self.s.tree.lines[n];
        let end = self.s.tale.folks.get(n).and_then(|f| f.end.clone());
        let (name, peak) = (l.name(), thousands(l.peak));
        let eater = end.as_ref().and_then(|e| e.eater).map(|e| self.name(e.0 as usize).to_string()).filter(|e| e != name);
        let (head, mut text) = match (end.as_ref().map_or(DEATHS, |e| e.cause), eater) {
            (tale::EATEN, Some(eater)) if self.eaten % 2 == 1 => (
                fill("{}: only crumbs left", &[&name]),
                fill("Police are looking for {}, last seen with a full belly near the scene. The missing species once had {} cells. The suspect says that it only came to look.", &[&eater, &peak]),
            ),
            (tale::EATEN, Some(eater)) => (
                fill("{} is off the menu", &[&name]),
                fill("The species has been eaten up, mostly by {}. In its best days it had {} cells. The guests found it delicious and ask whether there is any more.", &[&eater, &peak]),
            ),
            (tale::EATEN, None) => (fill("{} is off the menu", &[&name]), fill("The species has been eaten up to the last cell. In its best days there were {}. Nobody wants to have been there.", &[&peak])),
            (tale::STARVED, _) => (
                fill("{} closes for lack of food", &[&name]),
                fill("The whole species has starved. In its best days it had {} cells, and every one of them had seconds. The fridge was found empty.", &[&peak]),
            ),
            (tale::OLD_AGE, _) => (fill("{} retires for good", &[&name]), fill("The species has died of old age. There were once {} of its cells, and each thought that another one was seeing to the children.", &[&peak])),
            (tale::POISONED, _) => (
                fill("{} has breathed its last", &[&name]),
                fill("Breathing makes peroxide, and peroxide is poison. That was the end of a species of once {} cells. Our health desk still recommends breathing.", &[&peak]),
            ),
            (tale::BURST, _) => (fill("{} has burst", &[&name]), fill("Too much water got in, which nobody could have foreseen in the middle of a sea. The species once had {} cells.", &[&peak])),
            (tale::CROWDED, _) => (fill("{} crushed in the crowd", &[&name]), fill("The sea was too full. The species once had {} cells, and all of them wanted to sit in the same place.", &[&peak])),
            (tale::SUNBURN, _) => (fill("{} stayed in the sun too long", &[&name]), fill("The harsh light at the surface has burned the species away. It once had {} cells, and not a single bottle of sun cream.", &[&peak])),
            (tale::WEATHER, _) => (fill("{} could not stand the weather", &[&name]), fill("Too hot for some, too cold for the rest. The species once had {} cells and never agreed on a temperature.", &[&peak])),
            (tale::BROKEN, _) => (fill("{} lost the instructions", &[&name]), fill("Its DNA broke faster than anyone could mend it. The species once had {} cells, and in the end none of them could read the manual.", &[&peak])),
            (tale::VENOM, _) => (fill("{} poisoned by the neighbours", &[&name]), fill("Venom in the water, and nobody admits to anything. The species once had {} cells. The neighbours describe themselves as quiet people.", &[&peak])),
            (tale::ACID, _) => (fill("{} dissolved", &[&name]), fill("The water turned sour, and so did the mood. The species once had {} cells. Lemons have denied any involvement.", &[&peak])),
            (tale::LYSED, _) => (fill("Virus wipes out {}", &[&name]), fill("The species had survived hunger, frost and hunters. Then something came that is not even alive, and used its cells as a printing shop. It once had {} cells. The paper asks its readers to keep their distance.", &[&peak])),
            (tale::REMOVED, _) => (fill("Giant hand takes {}", &[&name]), fill("A giant hand reached into the sea and removed the species, once {} cells strong. The hand was not available for comment.", &[&peak])),
            _ => (fill("{} has left us", &[&name]), fill("The species has died out, and nobody can say exactly why. It once had {} cells. Please send no flowers, they would only be eaten.", &[&peak])),
        };
        self.eaten += usize::from(end.as_ref().is_some_and(|e| e.cause == tale::EATEN));
        if let Some(h) = end.and_then(|e| e.heir) {
            text += " ";
            text += &fill("Its descendant {} has already moved into the flat.", &[&self.name(h as usize)]);
        }
        self.about(n, 20.0 + 13.0 * (l.peak.max(1) as f32).log10(), head, text);
    }

    /// A new species has split off.
    fn arrival(&mut self, n: usize) {
        let l = &self.s.tree.lines[n];
        let Some(p) = self.s.tree.real_parent(n) else { return };
        let old = &self.s.tree.lines[p];
        let (name, parent) = (l.name(), old.name());
        let weight = 26.0 + 6.0 * (l.peak.max(1) as f32).log10();
        let job = |n: usize| self.s.tale.group(self.s.tree, n).name();
        if job(n) != job(p) {
            let text = fill("The family of {} has always had the same trade: {}. The young have had enough and now work as: {}. The parents are said to be speechless, but they always were.", &[&parent, &tr(job(p)), &tr(job(n))]);
            return self.about(n, weight + 32.0, fill("{} changes its job", &[&name]), text);
        }
        let new = changes(&old.genes, &l.genes).into_iter().next();
        match (self.any(4), new) {
            (0, Some((what, from, to))) => {
                let text = fill("The species has parted from {}. The boldest change: {}, from {} to {}. Critics speak of a daring collection.", &[&parent, &what, &from, &to]);
                self.about(n, weight, fill("The new look: {}", &[&name]), text);
            }
            (1, _) => {
                let text = fill("The newcomer comes from the family of {}, and insists that it is something quite different. The relatives can only tell under the microscope.", &[&parent]);
                self.about(n, weight, fill("{} wants to be unique", &[&name]), text);
            }
            (2, _) => {
                let text = fill("The proud parent species is {}. Mother and daughters are well, and there are more daughters every minute.", &[&parent]);
                self.about(n, weight, fill("It's a species! Welcome, {}", &[&name]), text);
            }
            _ => {
                let text = fill("Many small changes came between {} and its young. Now both sides go their own way. The older species is sure that it is only a phase.", &[&parent]);
                self.about(n, weight, fill("Family row: {} moves out", &[&name]), text);
            }
        }
    }

    /// Something was invented.
    fn invention(&mut self, f: &Find) {
        let n = &f.name;
        let (weight, head, text) = match f.what {
            0 => (58.0, fill("{} builds itself a study", &[n]), tr("For the first time, a cell keeps its DNA in a room of its own. The door is said to stay closed while it is thinking.")),
            1 => (60.0, fill("{} gets its own power station", &[n]), tr("Mitochondria burn sugar with oxygen, day and night. The neighbours have not complained so far. They would like some too.")),
            2 => (60.0, fill("{} discovers the free lunch", &[n]), tr("It makes sugar out of sunlight. Economists had ruled this out. The first uninvited guests are already on their way.")),
            3 => (64.0, fill("Scandal: {} eats the neighbours", &[n]), tr("Until now, everybody here made their own food. That is over. No table manners could be observed.")),
            4 => (66.0, fill("{} eats those who eat", &[n]), tr("The sea has its first hunter. The grazers call it an outrage that somebody should simply eat others.")),
            5 => (46.0, fill("{} puts on armor", &[n]), tr("Its new shell keeps out hungry mouths. Hugs have become difficult, but nobody had asked for any.")),
            6 => (56.0, fill("{} sees the light", &[n]), tr("The first eyespot can tell bright from dark. After a first look at the sea, its owner would like to know whether that was all.")),
            7 => (46.0, fill("{} cracks the whip", &[n]), tr("With a flagellum of its own, it swims wherever it likes. Where that is, it has not decided yet.")),
            8 => (46.0, fill("{} rows with hundreds of oars", &[n]), tr("Its cilia all beat in time. How it got hundreds of them to agree, our own editors would love to know.")),
            9 => (42.0, fill("{} sleeps through the crisis", &[n]), tr("When the food ran out, it simply rolled itself into a cyst. Please do not knock.")),
            11 => (52.0, fill("{} does without the sun", &[n]), tr("It lives on the heat of the deep and has never seen daylight. It says that it is not missing anything, and it cannot know better.")),
            12 => (54.0, fill("{} takes up two seats", &[n]), tr("The first giant is here, far bigger than everyone else. It says that it has only got heavy membranes.")),
            15 => (50.0, tr("One hundred generations!").to_string(), tr("A hundred mothers in a row have done it: each of them divided before she was eaten. The hundredth has no time for a party, as she is about to divide.")),
            // The others are told with the events.
            _ => return,
        };
        match self.s.tree.lines.iter().position(|l| l.name() == n) {
            Some(line) => self.about(line, weight, head, text.into()),
            None => self.plain(weight, head, text),
        }
    }

    /// The best of all cells so far.
    fn record(&mut self, what: usize, r: &Record) {
        let name = &r.name;
        let v = thousands(r.value as u32);
        let (head, text) = match what {
            0 => (fill("{} fits through no door", &[name]), fill("Size {}: no larger cell has ever been seen here. Its doctor urgently recommends dividing.", &[&v])),
            1 => (fill("Speed trap catches {}", &[name]), tr("No cell in this sea was ever faster. Its driving licence is gone. Strictly speaking, it never had one.").into()),
            2 => (fill("Happy birthday, {}!", &[name]), fill("One cell has reached the age of {}, a record for this sea. Its secret: never get eaten.", &[&clock(r.value as f64)])),
            3 => (fill("{} orders another round", &[name]), fill("Cells swallowed: {}. That is the record of this sea. Our reporter went to ask about its diet and has not come back.", &[&v])),
            _ => (fill("Big family party at {}", &[name]), fill("{} generations are a record. The speeches of the ancestors took so long that two more were born meanwhile.", &[&v])),
        };
        let line = self.s.tree.lines.iter().position(|l| l.name() == name);
        let face = r.genes().map(|genes| Face { genes, seed: r.seed });
        self.out.push(Story { weight: 31.0 - what as f32, head, text, face, caption: fill("{}, the record holder", &[name]), line });
    }

    /// The cell that the player has adopted.
    fn pet(&mut self, p: &Pet) {
        let gone = p.until.is_some_and(|u| u < self.from);
        if gone || p.since >= self.to && !self.now {
            return;
        }
        let name = &p.name;
        let left = p.until.filter(|u| self.within(*u));
        let end = p.life.moments.last().filter(|_| p.life.over && left.is_some());
        let count = |what: usize| p.life.moments.iter().filter(|m| m.what == what && self.within(m.age)).map(|m| m.times).sum::<u32>();
        let [ate, split, fled] = [tale::ATE, tale::SPLIT, tale::ESCAPED].map(count);
        let (weight, head, text) = if let Some(m) = end {
            let text = fill("The most famous cell of this sea is no more. The report says: “{}”. Its children: {}. The great eye has been rather damp ever since, which is hard to tell down here.", &[&tell_moment(self.s.tree, m), &p.life.count(tale::SPLIT)]);
            (84.0, fill("The sea mourns {}", &[name]), text)
        } else if left.is_some() {
            (50.0, fill("{} retires from public life", &[name]), tr("The great eye no longer follows this cell. It says that it wants to spend more time with its organelles.").to_string())
        } else if self.within(p.since) {
            (54.0, fill("{} gets a name", &[name]), tr("Of all the cells in this sea, the great eye has chosen this one. The others say that they never wanted a name, and that this one sounds silly.").to_string())
        } else if ate + split + fled > 0 {
            (46.0, fill("At home with {}", &[name]), fill("Swallowed this season: {}. Daughters: {}. Narrow escapes: {}. The most famous cell of this sea says that fame has not changed it. Only its genes have.", &[&ate, &split, &fled]))
        } else {
            (44.0, fill("{} does nothing at all", &[name]), tr("The most famous cell of this sea has not done a thing all season. Our photographer was there for every minute of it.").to_string())
        };
        let genes = pet_genes(self.s.tree, &p.life);
        let line = Some(p.life.line as usize).filter(|l| *l < self.s.tree.lines.len());
        self.out.push(Story { weight, head, text, face: genes.map(|genes| Face { genes, seed: p.life.seed }), caption: fill("{}, the pet of the great eye", &[name]), line });
    }

    fn counts(&self) -> [[u32; 2]; 4] {
        let tick = |age: f64| (age * STEPS_PER_SECOND) as u32;
        let h = self.s.history;
        let at = |t: f64| h.iter().rev().find(|h| h[0] <= tick(t)).or(h.first());
        std::array::from_fn(|k| [at(self.from).map_or(self.s.kinds[k], |h| h[k + 1]), if self.now { self.s.kinds[k] } else { at(self.to).map_or(0, |h| h[k + 1]) }])
    }

    /// How the four kinds of life are doing.
    fn numbers(&mut self) {
        let counts = self.counts();
        let everyone_gone = counts.iter().all(|c| c[1] == 0);
        for (k, [a, b]) in counts.into_iter().enumerate() {
            if a > 0 && b == 0 && !everyone_gone {
                let (head, text) = [
                    (tr("Last plant gone, salad cancelled"), tr("The plants have died out. The grazers stand in front of an empty buffet and look at each other for a little too long.")),
                    (tr("Plants cheer: no more nibbling"), tr("The grazers have died out. The plants are celebrating with a big party. For lack of legs, nobody is dancing.")),
                    (tr("Hunters gone, everyone sleeps well"), tr("The hunters have died out. For the first time in ages, the grazers do not look over their shoulders. They also have no shoulders.")),
                    (tr("The simple life is over"), tr("The simple cells have died out. They never had a nucleus, and they never missed it.")),
                ][k];
                self.plain(88.0, head, text);
                continue;
            }
            let (from, to) = (thousands(a), thousands(b));
            let ratio = b as f32 / a.max(1) as f32;
            if ratio > 1.5 && b > a + 100 {
                let (head, text) = match k {
                    0 => (tr("Green wave rolls through the sea"), fill("From {} to {}: the plants are taking over the sunny places. The grazers are looking forward to a long evening.", &[&from, &to])),
                    1 => (tr("Grazers multiply, plants get nervous"), fill("From {} to {}: the grazers are doing splendidly. The plants would love to run away, but have never learned how.", &[&from, &to])),
                    2 => (tr("More hunters: please swim faster"), fill("From {} to {}: the hunters have had many children, and all of them are hungry. Grazers should avoid the sea for now.", &[&from, &to])),
                    _ => (tr("Simple cells: less is more"), fill("From {} to {}: the simple cells are spreading. Their recipe for success is to have no plan and no nucleus.", &[&from, &to])),
                };
                self.plain((34.0 + 14.0 * ratio.log2()).min(68.0), head, text);
            } else if ratio < 0.6 && a > b + 100 {
                let (head, text) = match k {
                    0 => (tr("Plants vanish, grazers know nothing"), fill("From {} to {}: more than a third of the plants are missing. The grazers know nothing about it and wipe their mouths.", &[&from, &to])),
                    1 => (tr("Grazers wanted"), fill("From {} to {}: the grazers are getting fewer. The hunters are helping with the search and have asked for large plates.", &[&from, &to])),
                    2 => (tr("Hunters lose their bite"), fill("From {} to {}: the hunters are getting fewer. Among the grazers, the collection for a wreath has raised nothing so far.", &[&from, &to])),
                    _ => (tr("Simple cells: it's complicated"), fill("From {} to {}: the simple cells are getting fewer. They would worry about it if they had anything to worry with.", &[&from, &to])),
                };
                self.plain((34.0 - 14.0 * ratio.max(0.05).log2()).min(72.0), head, text);
            }
        }
        // Never before were there so many.
        let tick = (self.from * STEPS_PER_SECOND) as u32;
        let end = (self.to * STEPS_PER_SECOND) as u32;
        let most = |early: bool| self.s.history.iter().filter(|h| if early { h[0] < tick } else { h[0] >= tick && (h[0] <= end || self.now) }).map(|h| h[1..].iter().sum::<u32>()).max().unwrap_or(0);
        let (before, top) = (most(true), most(false));
        if before > 0 && top > 1000 && top as f32 > before as f32 * 1.08 {
            self.plain(43.0, tr("Sea fully booked"), fill("{} cells at the same time: it has never been this crowded. If you find a free place in the sun, better put a towel on it.", &[&thousands(top)]));
        }
    }

    /// The pages after the front page: food, health, sports and people.
    fn columns(&mut self) {
        let (tree, tale) = (self.s.tree, self.s.tale);
        let here = |n: u32, d: &Self| tree.lines.get(n as usize).is_some_and(|l| l.born < d.to && (l.alive() || l.ended > d.from) && l.notable());
        // Who ate whom most often.
        let mut meals: Vec<(u32, u32, f32)> = tale.web.iter().map(|(p, w)| (unpair(*p), w[0])).filter(|((a, b), _)| a != b && here(*a, self) && here(*b, self)).map(|((a, b), w)| (a, b, w)).collect();
        meals.sort_by(|a, b| b.2.total_cmp(&a.2).then((a.0, a.1).cmp(&(b.0, b.1))));
        meals.truncate(4);
        if !meals.is_empty() {
            let (eater, prey, _) = meals[self.any(meals.len())];
            let text = fill("“Tender, fresh and hardly any resistance.” {} comes here again and again and gives five out of five food vacuoles. The dish itself did not wish to comment.", &[&self.name(eater as usize)]);
            self.about(prey as usize, 33.0, fill("Restaurant guide: {}", &[&self.name(prey as usize)]), text);
        }
        // What they died of.
        let mut deaths = [0u32; FATES];
        for f in &tale.folks {
            let (a, b) = (fates_at(f, self.from, false), fates_at(f, self.to, self.now));
            (0..FATES).filter(|k| tale::deadly(*k)).for_each(|k| deaths[k] += b[k].saturating_sub(a[k]));
        }
        let all: u32 = deaths.iter().sum();
        if deaths[tale::REMOVED] > 0 {
            self.plain(47.0, tr("Giant hand seen over the sea"), tr("Again and again, cells vanish upward without a trace. The authorities ask everyone to stay calm and to look as small as possible."));
        }
        if let Some(k) = (0..FATES).filter(|k| tale::deadly(*k)).max_by_key(|k| deaths[*k]).filter(|_| all > 50) {
            self.plain(24.0, tr("Our health desk advises"), fill("Most common cause of death this season: “{}”, with {} of all cases. Doctors strongly advise against it.", &[&cause(k), &percent(deaths[k] as f32 / all as f32)]));
        }
        // Whoever is everywhere.
        let mut sizes: Vec<(u32, usize)> = tale.folks.iter().enumerate().map(|(n, f)| (count_at(f, self.to), n)).filter(|(_, n)| here(*n as u32, self)).collect();
        sizes.sort_by(|a, b| b.cmp(a));
        let sum: u32 = sizes.iter().map(|s| s.0).sum();
        if let Some((most, n)) = sizes.first().copied().filter(|s| sum > 200 && s.0 * 5 > sum * 2) {
            let text = fill("{} of all cells now belong to this species. The others are thinking about moving, but do not know where to.", &[&percent(most as f32 / sum as f32)]);
            self.about(n, 36.0, fill("{} is simply everywhere", &[&self.name(n)]), text);
        }
        // The race that the player has bet on.
        if let Some(b) = tale.bets.iter().rev().find(|b| b.until.is_some_and(|u| self.within(u))) {
            let best = b.field.iter().max_by_key(|f| f.2).map_or(b.line, |f| f.0) as usize;
            let (mine, best_name) = (self.name(b.line as usize).to_string(), self.name(best).to_string());
            if b.right() {
                self.about(b.line as usize, 57.0, fill("Sports: {} wins the race", &[&mine]), tr("The great eye above the sea had bet on it and was right. It shows no emotion, but it has not blinked for minutes.").into());
            } else {
                self.about(best, 57.0, fill("Sports: {} surprises everyone", &[&best_name]), fill("The great eye above the sea had bet on {}. It now says that it was never interested in sports.", &[&mine]));
            }
        } else if let Some(b) = tale.bet.as_ref().filter(|_| self.now) {
            if let Some(f) = b.field.iter().max_by_key(|f| f.2).filter(|f| f.2 > 0) {
                let text = fill("The great eye above the sea has bet on {}. The runners have not been told that there is a race.", &[&self.name(b.line as usize)]);
                self.about(f.0 as usize, 34.0, fill("Sports: {} is in the lead", &[&self.name(f.0 as usize)]), text);
            }
        }
        for p in tale.pets.iter().chain(&tale.pet) {
            self.pet(p);
        }
        // The cell that the player follows is a star down there. The pet has a story of its own.
        let lives = tale.lives.iter().filter(|l| tale.pet.as_ref().is_none_or(|p| p.life.seed != l.seed));
        let busy = |l: &tale::Life| l.moments.iter().filter(|m| self.within(m.age)).map(|m| m.times).sum::<u32>();
        if let Some(l) = lives.filter(|l| busy(l) > 0 && l.line != NONE).max_by_key(|l| (busy(l), l.seed)) {
            let count = |what: usize| l.moments.iter().filter(|m| m.what == what && self.within(m.age)).map(|m| m.times).sum::<u32>();
            let died = l.over && l.moments.last().is_some_and(|m| self.within(m.age));
            let line = l.line as usize;
            let name = self.name(line).to_string();
            let (weight, head, text) = if died {
                (49.0, fill("Star of {} is dead", &[&name]), fill("The great eye followed this cell wherever it went. Cells swallowed this season: {}. Daughters: {}. Autographs are now worth twice as much.", &[&count(tale::ATE), &count(tale::SPLIT)]))
            } else {
                (39.0, fill("Star of {} shows itself", &[&name]), fill("The great eye follows this cell wherever it goes. Cells swallowed this season: {}. Daughters: {}. It asks everyone to respect its privacy.", &[&count(tale::ATE), &count(tale::SPLIT)]))
            };
            self.about(line, weight, head, text);
        }
    }
}

/// How a pet looks: as it was last seen, or else like its species.
pub fn pet_genes(tree: &Tree, l: &Life) -> Option<Genes> {
    l.body.as_ref().and_then(|b| b.genes()).or_else(|| tree.lines.get(l.line as usize).map(|l| l.genes))
}

/// Writes one issue.
pub fn write(s: &Sources, issue: u32) -> Paper {
    let issue = issue.min(newest(s.age));
    let now = issue == newest(s.age);
    let from = issue as f64 * SEASON;
    let to = if now { s.age } else { from + SEASON };
    let mut d = Desk { s, from, to, now, dice: Dice(s.seed.wrapping_mul(31).wrapping_add(issue.wrapping_mul(2654435761)) | 1), eaten: 0, out: Vec::new() };
    if issue == 0 {
        d.opening();
    }
    d.events();
    d.numbers();
    // What the founders brought along is no news.
    for f in &s.tale.finds {
        let founder = s.tree.lines.iter().any(|l| l.name() == f.name && l.parent == NONE);
        if d.within(f.age) && (!founder || f.age > SEASON / 2.0) {
            d.invention(f);
        }
    }
    for (n, r) in s.tale.records.iter().enumerate() {
        // Whoever is first in a young sea holds every record. That is no news yet.
        let least = [0.0, 0.0, 300.0, 5.0, 10.0][n];
        if let Some(r) = r.as_ref().filter(|r| d.within(r.age) && r.age > 60.0 && r.value >= least) {
            d.record(n, r);
        }
    }
    d.columns();
    d.plain(7.0, tr("Nothing happened"), tr("Our reporter waited for news all season long and finally divided out of boredom. Both halves confirm it: nothing."));
    if issue > 0 {
        d.plain(10.0, tr("Correction"), tr("In our last issue, we wrote that the sea is wet. That is correct. We apologize for the confusion."));
    }
    d.plain(8.0, tr("Crossword postponed"), tr("Our puzzle editor has swallowed the crossword. The solution is expected to appear in the next few hours."));
    if issue == 0 {
        d.plain(11.0, tr("About this newspaper"), tr("This is our very first issue. If you like it, tell the others. If you do not, it is also rich in fibre."));
    }
    d.plain(9.0, tr("Letters to the editor"), tr("“I cannot read.” (Name known to the editors)"));
    let counts = d.counts();
    let mut stories = d.out;
    // The sort keeps the order of equals, so an issue always looks the same.
    stories.sort_by(|a, b| b.weight.total_cmp(&a.weight));
    let mut seen: Vec<usize> = Vec::new();
    // One species does not get more than two stories.
    stories.retain(|s| s.line.is_none_or(|l| {
        seen.push(l);
        seen.iter().filter(|x| **x == l).count() <= 2
    }));
    let first = (s.seed % 5) as usize + issue as usize * 3;
    Paper {
        issue,
        from,
        to,
        stories,
        ads: std::array::from_fn(|n| ad(first + n)),
        motto: [
            tr("Independent, impartial, semi-permeable"),
            tr("All the news that fits through the membrane"),
            tr("Read by more than half of all nuclei"),
            tr("Appears four times a year"),
        ][(s.seed.wrapping_add(issue) % 4) as usize],
        weather: [tr("Wet. The days are getting brighter."), tr("Wet and warm. Sun cream advised."), tr("Wet. The evenings are drawing in."), tr("Wet and cold. Better stay in your cyst.")][issue as usize % 4],
        counts,
    }
}

/// Small ads. Their number has no factor in common with three, so that all of them get a turn.
const ADS: usize = 16;
fn ad(n: usize) -> (&'static str, &'static str) {
    match n % ADS {
        0 => (tr("Flagellum, hardly used"), tr("Long, with a strong beat. Buyer must swim here to collect.")),
        1 => (tr("Room to let"), tr("Vacuole with sea views on all sides. Last tenant was digested.")),
        2 => (tr("Not lonely"), tr("Single cell seeks nobody. I divide on my own.")),
        3 => (tr("Lost"), tr("One electron, very negative. Finder may keep the charge.")),
        4 => (tr("Diet tip"), tr("Lose half your weight in one minute: divide!")),
        5 => (tr("Help wanted"), tr("Mitochondrion, full time, no holidays. We pay in sugar.")),
        6 => (tr("Sun cream"), tr("Factor 50 for thin membranes. Not suitable for chloroplasts.")),
        7 => (tr("Cyst, sleeps one"), tr("Quiet and dark. Waking up is not included.")),
        8 => (tr("Evening course"), tr("Osmosis for beginners. Just let it sink in.")),
        9 => (tr("Moving house?"), tr("We carry everything along the microtubules. Step by step.")),
        10 => (tr("Insurance"), tr("Covers you against being eaten. Pays out to the eater.")),
        11 => (tr("Golgi Parcels"), tr("We sort, wrap and deliver. Please do not eat the courier.")),
        12 => (tr("Apology"), tr("To the cell I swallowed yesterday: it was nothing personal.")),
        13 => (tr("Quiet area"), tr("No noise and no neighbours, ever since the hunter moved in.")),
        14 => (tr("Brain wanted"), tr("Mine only ever says: swim left. Would also swap.")),
        _ => (tr("Recipe of the season"), tr("Take one cell. Swallow. Wait. Serves one.")),
    }
}

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use crate::tree::{Event, Line};
    use bytemuck::Zeroable;

    fn world() -> (Tree, Tale, Vec<Count>) {
        let line = |name: &str, kind, parent, born| {
            let mut g = Genes::zeroed();
            (g.kind, g.size) = (kind, 100.0);
            let mut l = Line::new(name, g, parent, 0, born);
            (l.peak, l.now) = (900, 500);
            l
        };
        let mut tree = Tree::new(vec![line("Alga", 0, NONE, 0.0), line("Grazer", 1, NONE, 0.0), line("Alga nova", 0, 0, 700.0), line("Alga ferox", 2, 0, 1700.0)], vec![]);
        tree.lines[1].ended = 1300.0;
        tree.lines[1].now = 0;
        tree.events = vec![
            Event { age: 700.0, what: tree::SPECIES_NEW, species: 2 },
            Event { age: 1300.0, what: tree::SPECIES_GONE, species: 1 },
            Event { age: 1700.0, what: tree::SPECIES_NEW, species: 3 },
        ];
        let mut tale = Tale::default();
        tale.folks = vec![Folk::default(); 4];
        tale.folks[1].end = Some(tale::End { cause: tale::EATEN, share: 0.9, peak: 900, fall: 60.0, eater: Some((3, 1.0)), prey: None, heir: None, births: 0.5 });
        let step = |age: f64| (age * STEPS_PER_SECOND) as u32;
        let history = vec![[step(1.0), 1000, 900, 50, 300], [step(600.0), 3000, 800, 50, 290], [step(1500.0), 3100, 0, 60, 280], [step(2100.0), 3000, 0, 62, 270]];
        (tree, tale, history)
    }

    #[test]
    fn an_issue_tells_its_own_season_and_no_other() {
        let (tree, tale, history) = world();
        let s = Sources { seed: 4, age: 2200.0, tree: &tree, tale: &tale, history: &history, kinds: [3000, 0, 62, 270] };
        assert_eq!((newest(0.0), newest(1000.0), newest(s.age)), (0, 0, 3));
        let all: Vec<Paper> = (0..4).map(|n| write(&s, n)).collect();
        let tells = |p: &Paper, t: &str| p.stories.iter().any(|s| s.head.contains(t));
        assert!(tells(&all[0], "New sea opens") && !tells(&all[1], "New sea opens"));
        assert!(all[1].stories.iter().any(|s| s.line == Some(2)), "the new species");
        assert!(all[0].stories.iter().all(|s| !matches!(s.line, Some(2 | 3))), "nobody knows the future");
        assert!(tells(&all[2], "Grazer is off the menu") && all[2].stories.iter().any(|s| s.text.contains("mostly by Alga ferox")));
        assert_eq!(all[2].stories[0].head, "Plants cheer: no more nibbling", "the biggest event is on top");
        assert!(tells(&all[3], "Alga ferox changes its job"));
        for p in &all {
            assert!(p.stories.len() >= 4 && p.stories.windows(2).all(|w| w[0].weight >= w[1].weight));
            assert!(p.stories.iter().all(|s| !s.head.contains("{}") && !s.text.contains("{}")));
            assert_eq!(write(&s, p.issue).stories, p.stories, "it always reads the same");
        }
        assert_ne!(all[0].ads, all[1].ads);
    }

    #[test]
    fn the_pet_is_famous() {
        let (tree, mut tale, history) = world();
        let life = Life { seed: 5, slot: 1, line: 0, since: 600.0, generation: 3, moments: vec![], over: false, place: None, body: None };
        let moment = |age, what, who, times| tale::Moment { age, what, who, times };
        let pet = Pet { name: "Pip".into(), life, kin: vec![], mother: None, since: 600.0, until: None, late: 0 };
        tale.pet = Some(pet);
        let heads = |tale: &Tale, n: u32| -> Vec<String> {
            let s = Sources { seed: 4, age: 2400.0, tree: &tree, tale, history: &history, kinds: [500, 0, 500, 0] };
            write(&s, n).stories.iter().filter(|s| s.head.contains("Pip")).map(|s| s.head.clone()).collect()
        };
        assert!(heads(&tale, 0).is_empty(), "nobody knew it yet");
        assert_eq!((heads(&tale, 1), heads(&tale, 2)), (vec!["Pip gets a name".to_string()], vec!["Pip does nothing at all".to_string()]));
        let p = tale.pet.as_mut().unwrap();
        p.life.moments = vec![moment(1200.0, tale::ATE, Some(1), 2), moment(1700.0, tale::EATEN, Some(3), 1)];
        (p.life.over, p.until) = (true, Some(1700.0));
        assert_eq!((heads(&tale, 2), heads(&tale, 3)), (vec!["At home with Pip".to_string()], vec!["The sea mourns Pip".to_string()]));
        // The same, once another one is the pet.
        tale.pets = tale.pet.take().into_iter().collect();
        assert_eq!(heads(&tale, 3), ["The sea mourns Pip"]);
    }

    #[test]
    fn a_dead_sea_still_has_a_paper() {
        let (mut tree, tale, mut history) = world();
        tree.events.push(Event { age: 2150.0, what: tree::LIFE_GONE, species: NONE });
        history.push([(2160.0 * STEPS_PER_SECOND) as u32, 0, 0, 0, 0]);
        let mut s = Sources { seed: 4, age: 2200.0, tree: &tree, tale: &tale, history: &history, kinds: [0; 4] };
        assert_eq!(write(&s, 9).stories[0].head, "Everyone is dead");
        s.age = 4000.0;
        assert_eq!(write(&s, 9).stories[0].head, "Still nobody here");
        // Even without any notes, as in worlds from older versions.
        let (tree, tale) = (Tree::default(), Tale::default());
        let s = Sources { seed: 1, age: 0.0, tree: &tree, tale: &tale, history: &[], kinds: [0, 0, 0, 1] };
        assert_eq!(write(&s, 0).stories[0].head, "Sea gets its first resident");
    }
}

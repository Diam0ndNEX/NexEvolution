//! Predictions: guess which species will rule after many generations, and let the world run to see.
use super::*;
use crate::lang::{cells, thousands};
use crate::tale::{family, Bet};
use crate::ui::{bold, faint, italic, jost, text, BONE, KINDS, LEFT, RIGHT, SOFT, TROUBLE};
use egui::{pos2, vec2, Align, Rect};

const GOALS: [u32; 4] = [10, 100, 1000, 10_000];

impl App {
    pub(super) fn bets(&mut self, k: &mut Kit) {
        let live = self.live.as_ref().unwrap();
        let (tree, tale) = (&live.world.tree, &live.world.tale);
        let wins = tale.bets.iter().filter(|b| b.right()).count();
        if !tale.bets.is_empty() {
            k.words(pos2(k.size.x - 60.0, 132.0), RIGHT, fill("Right so far: {} of {}", &[&wins, &tale.bets.len()]), text(20.0), SOFT);
        }
        let show_old = tale.bet.is_none() && !self.menus.book.new_bet && !tale.bets.is_empty();
        let bet = if show_old { tale.bets.last() } else { tale.bet.as_ref() };
        if let Some(b) = bet {
            // A race: everybody's bar grows with the family.
            let done = b.until.is_some();
            let mut race = b.field.clone();
            race.sort_by_key(|f| std::cmp::Reverse(f.2));
            let title = match (done, b.right()) {
                (true, true) => tr("You were right!"),
                (true, false) => tr("Life went another way"),
                _ => tr("The race is on"),
            };
            k.words(pos2(100.0, 146.0), LEFT, title, jost(38.0), if done && !b.right() { TROUBLE } else { BONE });
            let name = |n: u32| tree.lines.get(n as usize).map_or("?", |l| l.name());
            let passed = if done { b.goal } else { (tale.passed() as u32).min(b.goal) };
            let t = fill("You chose {}. Generation {} of {}.", &[&name(b.line), &thousands(passed), &thousands(b.goal)]);
            k.words(pos2(100.0, 192.0), LEFT, t, text(21.0), SOFT);
            let r = Rect::from_min_size(pos2(100.0, 218.0), vec2(k.size.x - 200.0, 8.0));
            k.ui.painter().rect_filled(r, 4.0, faint(BONE, 0.15));
            k.ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(r.width() * passed as f32 / b.goal.max(1) as f32, 8.0)), 4.0, BONE);
            let most = race.iter().map(|f| f.2.max(f.1)).max().unwrap_or(1).max(1) as f32;
            let mut y = 282.0;
            for (place, (n, then, now)) in race.iter().enumerate() {
                let color = tree.lines.get(*n as usize).map_or(SOFT, |l| KINDS[l.genes.kind as usize % 4]);
                let mine = *n == b.line;
                let row = Rect::from_min_size(pos2(80.0, y - 28.0), vec2(k.size.x - 160.0, 56.0));
                if mine {
                    k.ui.painter().rect_filled(row, 28.0, faint(BONE, 0.1));
                }
                k.words(pos2(128.0, y), RIGHT, (place + 1).to_string(), bold(20.0), SOFT);
                k.words(pos2(150.0, y), LEFT, name(*n), italic(if mine { 24.0 } else { 21.0 }), if *now > 0 { BONE } else { SOFT });
                let long = k.size.x - 720.0;
                let bar = |v: u32| Rect::from_min_size(pos2(430.0, y - 8.0), vec2((long * v as f32 / most).max(3.0), 16.0));
                k.ui.painter().rect_filled(bar(*now), 8.0, faint(color, if mine { 1.0 } else { 0.6 }));
                // Where it started.
                let x = bar(*then).right();
                k.line(vec![pos2(x, y - 13.0), pos2(x, y + 13.0)], 2.0, faint(BONE, 0.6));
                let t = if *now > 0 { cells(*now) } else { tr("died out").into() };
                k.words(pos2(k.size.x - 100.0, y), RIGHT, t, bold(20.0), if *now > 0 { BONE } else { SOFT });
                y += 64.0;
            }
            k.words(pos2(150.0, y + 4.0), LEFT, tr("Descendants count for their ancestor. The light mark shows where each one started."), text(18.0), SOFT);
            let low = pos2(94.0, k.size.y - 80.0);
            if done {
                if k.pill("new bet", low, tr("New prediction"), 21.0, true).clicked() {
                    self.menus.book.new_bet = true;
                }
            } else {
                let turbo = k.pill("bet turbo", low, tr("Fast-forward"), 21.0, true);
                let off = k.pill("no bet", pos2(turbo.rect.right() + 14.0, low.y), tr("Give up"), 21.0, false).clicked();
                if turbo.clicked() {
                    (self.speed, self.paused, self.owed) = (TURBO, false, 0.0);
                    self.go(Page::World);
                } else if off {
                    self.live.as_mut().unwrap().world.tale.bet = None;
                }
            }
            return;
        }
        // Choosing: the largest families there are.
        let mut field: Vec<usize> = (0..tree.lines.len()).filter(|n| tree.lines[*n].now > 0 && tree.lines[*n].notable()).collect();
        field.sort_by_key(|n| std::cmp::Reverse(tree.lines[*n].now));
        field.truncate(9);
        if field.len() < 2 || tale.whole.is_empty() {
            k.lines(pos2(100.0, 150.0), 640.0, tr("A prediction needs at least two species. Give the world a little time."), text(21.0), SOFT, Align::Min);
            return;
        }
        k.words(pos2(100.0, 146.0), LEFT, tr("Who will rule the world?"), jost(38.0), BONE);
        k.words(pos2(100.0, 190.0), LEFT, tr("Choose a species. Its descendants count too."), text(21.0), SOFT);
        let chosen = self.menus.book.guess.filter(|g| field.contains(g));
        let mut pick = None;
        let step = vec2((k.size.x - 160.0) / 3.0, (k.size.y - 480.0) / 3.0);
        for (i, n) in field.iter().enumerate() {
            let l = &tree.lines[*n];
            let r = Rect::from_min_size(pos2(80.0 + step.x * (i % 3) as f32, 226.0 + step.y * (i / 3) as f32), step).shrink(9.0);
            let a = k.press(("guess", *n), r);
            let on = chosen == Some(*n);
            k.ui.painter().rect_filled(r, 26.0, faint(BONE, if on { 0.2 } else if a.hovered() { 0.12 } else { 0.05 }));
            if on {
                k.ui.painter().rect_stroke(r, 26.0, egui::Stroke::new(2.0, BONE), egui::StrokeKind::Inside);
            }
            let color = KINDS[l.genes.kind as usize % 4];
            let c = pos2(r.left() + 62.0, r.center().y);
            self.menus.library.gallery.show(k, &l.genes, c, 50.0, color);
            // How its number went until now.
            if let Some(f) = tale.folks.get(*n) {
                let mut v: Vec<f32> = f.samples.iter().map(|s| s.count as f32).collect();
                v.push(l.now as f32);
                k.graph(Rect::from_min_max(pos2(r.left() + 130.0, r.bottom() - 48.0), pos2(r.right() - 28.0, r.bottom() - 16.0)), &v, color);
            }
            k.words(pos2(r.left() + 130.0, r.top() + 34.0), LEFT, l.name(), italic(25.0), BONE);
            k.words(pos2(r.left() + 130.0, r.top() + 64.0), LEFT, format!("{}, {}", tr(tale.group(tree, *n).name()), cells(l.now)), text(18.0), SOFT);
            if a.clicked() {
                pick = Some(*n);
            }
        }
        let y = k.size.y - 214.0;
        k.words(pos2(100.0, y), LEFT, tr("After how many generations?"), jost(24.0), BONE);
        let mut x = 94.0;
        let mut goal = self.menus.book.goal.min(GOALS.len() - 1);
        for (n, g) in GOALS.iter().enumerate() {
            let a = k.pill(("goal", n), pos2(x, y + 24.0), &thousands(*g), 21.0, n == goal);
            x = a.rect.right() + 6.0;
            if a.clicked() {
                goal = n;
            }
        }
        // How long that takes, going by how long a generation took so far.
        let age = live.world.age();
        let first = tale.whole.first().map_or(1.0, |s| s.traits[7]);
        let last = tale.whole.last().unwrap();
        if last.traits[7] - first > 0.5 {
            let each = (last.age - tale.whole[0].age) / (last.traits[7] - first) as f64;
            k.words(pos2(x + 20.0, y + 43.0), LEFT, fill("about {} of world time", &[&clock(each * GOALS[goal] as f64)]), text(19.0), SOFT);
        }
        let ready = chosen.or(pick);
        let start = k.pill("bet", pos2(94.0, k.size.y - 108.0), tr("Make this prediction"), 23.0, ready.is_some()).clicked();
        if let (true, Some(line)) = (start, chosen) {
            let all: Vec<u32> = field.iter().map(|n| *n as u32).collect();
            let field = all.iter().map(|n| (*n, family(tree, *n, &all))).map(|(n, c)| (n, c, c)).collect();
            let bet = Bet { line: line as u32, field, since: age, until: None, from: last.traits[7], goal: GOALS[goal] };
            self.live.as_mut().unwrap().world.tale.bet = Some(bet);
            self.menus.book.new_bet = false;
        }
        self.menus.book.goal = goal;
        if pick.is_some() {
            self.menus.book.guess = pick;
        }
    }
}

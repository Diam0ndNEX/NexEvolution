use super::{
    demo::{follow, play, story},
    ears::Ears,
    mood::{Census, Mood},
    Engine, Event, Place, Scene, Tap,
};
use crate::{
    map::MapPlan,
    soak::Soak,
    species::Start,
    world::{Cell, Recipe, World, BALANCE, MUTATION},
};
use std::mem::offset_of;

fn loud(sound: &[[f32; 2]]) -> f32 {
    (sound.iter().flatten().map(|x| x * x).sum::<f32>() / sound.len().max(1) as f32).sqrt()
}

#[test]
fn music_grows_with_life_and_thins_out_after_a_loss() {
    let mut mood = Mood::default();
    let sound = play(100.0, |t, e| follow(&mut mood, story(t), e));
    assert!(sound.iter().flatten().all(|x| x.is_finite() && x.abs() < 0.99));
    let part = |from: usize, to: usize| loud(&sound[from * 48_000..to * 48_000]);
    let (first, full, after) = (part(4, 14), part(52, 62), part(70, 80));
    assert!(full > first * 1.8, "grows: {first} to {full}");
    assert!(after < full * 0.6, "thins out: {full} to {after}");
}

#[test]
fn moods_follow_the_counts() {
    let full = Census { alive: 80_000, room: 100_000, kinds: [60_000, 15_000, 3_000, 2_000], species: 40 };
    let few = Census { alive: 8_000, species: 9, kinds: [6_000, 1_500, 300, 200], ..full };
    let mut m = Mood::default();
    for _ in 0..600 {
        assert_eq!(m.count(full, 0.1), 0.0, "nothing was lost");
    }
    let before = m.life;
    assert!(m.count(few, 0.1) > 0.7);
    assert!(m.life < before);
    // It is told once, and time heals it.
    assert_eq!(m.count(few, 0.1), 0.0);
    for _ in 0..3000 {
        m.count(few, 0.1);
    }
    assert!(m.loss < 0.05);
    // The hunters die out.
    assert!(m.count(Census { kinds: [6_300, 1_500, 0, 200], ..few }, 0.1) > 0.5);
    assert_eq!(m.kinds[2], 0.0);
    // Everything dies out.
    assert_eq!(m.count(Census { alive: 0, room: 100_000, kinds: [0; 4], species: 0 }, 0.1), 1.0);
    assert_eq!(m.life, 0.0);
    // One cell alone is not nothing.
    let mut m = Mood::default();
    m.count(Census { alive: 1, room: 100_000, kinds: [0, 0, 0, 1], species: 1 }, 0.1);
    assert!(m.life > 0.0 && m.life < 0.2);
}

#[test]
fn near_water_is_louder_and_silence_is_silent() {
    let near = Scene { water: 1.0, volume: [0.0, 1.0], ..Default::default() };
    let vent = |close: f32| loud(&play(8.0, |_, e| e.set(Scene { vent: 1.0, close, ..near }))[4 * 48_000..]);
    assert!(vent(1.0) > vent(0.0) * 1.5);
    let storm = |storm: f32| loud(&play(12.0, |_, e| e.set(Scene { storm, depth: 0.0, ..near }))[4 * 48_000..]);
    assert!(storm(1.0) > storm(0.0) * 2.0);
    let one = |event: Option<Event>| {
        loud(&play(1.0, |t, e: &mut Engine| {
            e.set(near);
            if let (true, Some(v)) = (t == 0.0, event) {
                e.event(v);
            }
        }))
    };
    let calm = one(None);
    assert!(one(Some(Event::Swallow { size: 0.8, pan: 0.0, loud: 1.0, wait: 0.2 })) > calm * 1.5);
    assert!(one(Some(Event::Divide { size: 0.8, pan: 0.0, loud: 1.0, wait: 0.2 })) > calm * 1.5);
    let mute = play(2.0, |_, e| {
        e.set(Scene { life: 1.0, kinds: [1.0; 4], vent: 1.0, volume: [0.0; 2], ..near });
        e.event(Event::Swallow { size: 0.8, pan: 0.0, loud: 1.0, wait: 0.0 });
    });
    assert_eq!(loud(&mute), 0.0);
}

const PLACES: [Place; 8] = [Place::Open, Place::Shallows, Place::Deep, Place::Vents, Place::Ice, Place::Brine, Place::Caves, Place::Menu];

#[test]
fn every_place_has_music_that_can_go_on() {
    for p in PLACES {
        let st = super::places::style(p);
        assert!(st.home < st.chords.len());
        assert!(st.scale.windows(2).all(|w| w[0] < w[1]) && st.scale[4] - st.scale[0] < 12.0, "{p:?}");
        for c in st.chords {
            assert!(c.next.iter().all(|n| !n.is_empty() && n.iter().all(|i| *i < st.chords.len())), "{p:?}");
            assert!(c.notes.windows(2).all(|w| w[0] < w[1]), "{p:?}");
        }
    }
    // No place is much louder than another, and moving between them never cracks.
    let full = Scene { life: 0.95, kinds: [1.0, 0.9, 0.6, 0.7], volume: [0.7, 0.0], ..Default::default() };
    let levels = PLACES.map(|place| loud(&play(24.0, |_, e| e.set(Scene { place, ..full }))[12 * 48_000..]));
    let (low, high) = levels.iter().fold((f32::MAX, 0.0f32), |(a, b), l| (a.min(*l), b.max(*l)));
    assert!(high < low * 2.2, "{levels:?}");
    let sound = play(48.0, |t, e| {
        let night = if t > 24.0 { 1.0 } else { 0.0 };
        e.set(Scene { place: PLACES[(t / 6.0) as usize % 8], night, danger: 1.0, volume: [1.0; 2], ..full })
    });
    assert!(sound.iter().flatten().all(|x| x.is_finite() && x.abs() < 0.985));
}

#[test]
fn each_tap_is_heard_and_ends() {
    use Tap::*;
    for t in [Press, Open, Back, Pause, Resume, Heal, Breed, Remove, Place, Copy, Edit, Keep, Photo] {
        let sound = play(9.5, |s, e| {
            e.set(Scene { volume: [0.0, 1.0], ..Default::default() });
            if s == 1.0 {
                e.event(Event::Tap(t));
            }
        });
        let top = |a: f32, b: f32| sound[(a * 48e3) as usize..(b * 48e3) as usize].iter().flatten().fold(0.0f32, |m, x| m.max(x.abs()));
        assert!(top(0.0, 1.0) < 1e-3);
        assert!((0.015..0.6).contains(&top(1.0, 3.0)), "{t:?} {}", top(1.0, 3.0));
        assert!(top(8.8, 9.5) < 0.004, "{t:?} {}", top(8.8, 9.5));
    }
}

#[test]
fn what_happens_in_silence_is_not_heard_later() {
    let with = |taps: bool| {
        loud(&play(6.0, |t, e| {
            e.set(Scene { volume: [if t < 3.0 { 0.0 } else { 1.0 }; 2], ..Default::default() });
            if taps && t < 2.9 {
                e.event(Event::Tap(Tap::Heal));
                e.event(Event::Swallow { size: 0.8, pan: 0.0, loud: 1.0, wait: 0.2 });
                e.event(Event::Loss(1.0));
            }
        }))
    };
    assert_eq!(with(true), with(false));
}

/// Hundreds of events at once must neither crack nor pile up.
#[test]
fn a_crowd_is_not_too_loud() {
    let all = Scene { life: 1.0, kinds: [1.0; 4], water: 1.0, close: 1.0, vent: 1.0, storm: 1.0, depth: 0.0, volume: [1.0; 2], ..Default::default() };
    let sound = play(12.0, |t, e| {
        e.set(all);
        for i in 0..4 {
            let (size, pan) = (0.3 + 0.3 * i as f32, i as f32 * 0.5 - 0.7);
            e.event(if (t * 30.0) as u32 % 2 == 0 { Event::Swallow { size, pan, loud: 1.2, wait: 0.0 } } else { Event::Divide { size, pan, loud: 1.2, wait: 0.0 } });
        }
        e.event(Event::NewSpecies);
        e.event(Event::Loss(1.0));
    });
    assert!(sound.iter().flatten().all(|x| x.is_finite() && x.abs() < 0.985));
}

#[test]
fn ears_hear_what_the_world_counts() {
    let s = Soak::new().unwrap();
    let mut w = World::new(&s.device, &s.queue, &s.pipes, Recipe { scale: 4000, one_cell: false, start: Start::Full, map: MapPlan::classic([crate::map::Wish::Any; 6]), seed: 3, balance: BALANCE, mutation: MUTATION });
    s.wait();
    let mut ears = Ears::new(&s.device, &w);
    let (middle, half) = (w.size.map(|v| v / 2.0), w.size.map(|v| v / 2.0));
    let ask = |ears: &mut Ears, w: &World| {
        ears.ask(&s.device, &s.queue, w, middle, half);
        s.wait();
        ears.answer().expect("an answer")
    };
    // The first look only remembers.
    assert_eq!(ask(&mut ears, &w).count, 0);
    // Ten cells get a large meal and ten others a crumb.
    let fill = |slot: usize, carbon: i32| s.queue.write_buffer(&w.cells, (slot * size_of::<Cell>() + offset_of!(Cell, gut_c)) as u64, bytemuck::bytes_of(&carbon));
    (0..10).for_each(|n| fill(n, 900));
    (10..20).for_each(|n| fill(n, 30));
    let r = ask(&mut ears, &w);
    assert_eq!((r.count, r.heard.iter().filter(|h| h.what == 1).count()), (10, 10));
    assert_eq!(ask(&mut ears, &w).count, 0, "each meal is heard once");
    s.steps(&mut w, 300, 1);
    ask(&mut ears, &w);
    let a = s.count(&mut w);
    let mut found = [0u32; 3];
    let (mut lost, mut swum) = (0, 0.0f32);
    for _ in 0..450 {
        s.steps(&mut w, 2, 1);
        let r = ask(&mut ears, &w);
        assert!(r.swim_side.abs() <= 1.0 && (0.0..=1.0).contains(&r.effort));
        swum = swum.max(r.swim);
        lost += r.count - r.heard.len() as u32;
        for h in &r.heard {
            assert!(h.at.iter().all(|v| v.abs() <= 1.0) && h.size > 0.1 && h.size < 2.5, "{:?} {}", h.at, h.size);
            found[h.what as usize] += 1;
        }
    }
    let b = s.count(&mut w);
    let (born, eaten) = (b.born - a.born, b.eaten - a.eaten);
    println!("lived {}, born {born}, heard {}; eaten {eaten}, heard {}; not listed {lost}", b.alive, found[2], found[1]);
    assert_eq!(found[0], 0);
    assert!(born > 50);
    assert!(swum > 0.0);
    assert!(found[2] <= born && found[2] * 10 >= born * 9);
    // Two meals between two looks sound like one, and pieces that are bitten off sound like meals, too.
    assert!(found[1] <= eaten * 2 && found[1] * 10 + 10 >= eaten * 7);
    // Each part of the sea is known by its ground.
    let mut known = 0;
    for (n, at) in w.spots.iter().enumerate().filter_map(|(n, s)| s.map(|s| (n, s))) {
        ears.ask(&s.device, &s.queue, &w, [at[0] * w.size[0], at[1] * w.size[1]], w.size.map(|v| v * 0.02));
        s.wait();
        assert_eq!(ears.answer().unwrap().place, Place::AREAS[n + 1]);
        known += 1;
    }
    assert!(known > 0);
    // Nothing is heard that is out of view.
    ears.ask(&s.device, &s.queue, &w, [0.0, -500.0], [1.0, 1.0]);
    s.wait();
    let none = ears.answer().unwrap();
    assert_eq!((none.count, none.vent), (0, 0.0));
}

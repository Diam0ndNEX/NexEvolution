//! Measures how smoothly cells move on the screen while the game runs. Only for tests: it works when
//! `NEX_MOTION` names a file for the results.
use crate::world::Cell;
use std::{
    cell::RefCell,
    collections::VecDeque,
    path::PathBuf,
    sync::{
        atomic::{AtomicU32, Ordering},
        Arc,
    },
};

const FOLLOWED: usize = 2048;
const SHOWN: usize = crate::view::SHOWN_BYTES as usize;
const CELL: usize = size_of::<Cell>();
const BUFFERS: usize = 8;

struct Shot {
    buf: wgpu::Buffer,
    /// 0 copied, 1 on its way back, 2 here, 3 lost.
    state: Arc<AtomicU32>,
    picture: u64,
    dt: f64,
    alpha: f32,
}
#[derive(Clone, Copy, Default)]
struct Seen {
    seed: u32,
    radius: f32,
    real: [f32; 2],
    shown: [f32; 2],
}
struct Look {
    picture: u64,
    dt: f64,
    cells: Vec<Seen>,
}
/// Sums over all cells and pictures.
#[derive(Default)]
struct Sums {
    speed: f64,
    change: f64,
    leaps: u64,
}
#[derive(Default)]
struct State {
    free: Vec<wgpu::Buffer>,
    waiting: VecDeque<Shot>,
    looks: VecDeque<Look>,
    picture: u64,
    real: Sums,
    shown: Sums,
    behind: f64,
    counted: u64,
    pictures: u64,
    times: Vec<f64>,
}
pub struct Meter {
    out: PathBuf,
    width: f32,
    cells: u64,
    state: RefCell<State>,
}
impl Meter {
    pub fn new(device: &wgpu::Device, width: f32, capacity: u32) -> Option<Self> {
        let out = std::env::var_os("NEX_MOTION")?.into();
        let cells = (capacity as u64).min(FOLLOWED as u64);
        let usage = wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST;
        let size = cells * (SHOWN + CELL) as u64;
        let free = (0..BUFFERS).map(|_| device.create_buffer(&wgpu::BufferDescriptor { label: Some("motion"), size, usage, mapped_at_creation: false })).collect();
        Some(Self { out, width, cells, state: RefCell::new(State { free, ..Default::default() }) })
    }

    /// Call once for each picture, after the places of its cells were worked out.
    pub fn look(&self, enc: &mut wgpu::CommandEncoder, shown: &wgpu::Buffer, cells: &wgpu::Buffer, dt: f64, alpha: f32) {
        let s = &mut *self.state.borrow_mut();
        // The last picture has been sent to the card by now, so its copy can be asked for.
        for shot in s.waiting.iter().filter(|s| s.state.load(Ordering::Acquire) == 0) {
            shot.state.store(1, Ordering::Release);
            let state = shot.state.clone();
            shot.buf.slice(..).map_async(wgpu::MapMode::Read, move |r| state.store(if r.is_ok() { 2 } else { 3 }, Ordering::Release));
        }
        while s.waiting.front().is_some_and(|f| f.state.load(Ordering::Acquire) >= 2) {
            let shot = s.waiting.pop_front().unwrap();
            if shot.state.load(Ordering::Acquire) == 2 {
                if let Ok(raw) = shot.buf.slice(..).get_mapped_range() {
                    let look = self.read(&raw[..], &shot);
                    s.looks.push_back(look);
                }
                shot.buf.unmap();
            }
            s.free.push(shot.buf);
            self.compare(s);
        }
        s.picture += 1;
        s.times.push(dt);
        if let Some(buf) = s.free.pop() {
            enc.copy_buffer_to_buffer(shown, 0, &buf, 0, self.cells * SHOWN as u64);
            enc.copy_buffer_to_buffer(cells, 0, &buf, self.cells * SHOWN as u64, self.cells * CELL as u64);
            s.waiting.push_back(Shot { buf, state: Default::default(), picture: s.picture, dt, alpha });
        }
        if s.picture % 120 == 0 {
            let _ = std::fs::write(&self.out, report(s));
        }
    }

    fn read(&self, raw: &[u8], shot: &Shot) -> Look {
        let (shown, cells) = raw.split_at(self.cells as usize * SHOWN);
        let one = |(s, c): (&[u8], &[u8])| {
            let c: Cell = bytemuck::pod_read_unaligned(c);
            let f = |i: usize| f32::from_le_bytes(s[i * 4..i * 4 + 4].try_into().unwrap());
            let real = [0, 1].map(|i| c.prev[i] + (c.pos[i] - c.prev[i]) * shot.alpha);
            Seen { seed: if c.alive == 1 && f(14).to_bits() == c.seed { c.seed } else { 0 }, radius: c.radius, real, shown: [f(0), f(1)] }
        };
        Look { picture: shot.picture, dt: shot.dt, cells: shown.chunks_exact(SHOWN).zip(cells.chunks_exact(CELL)).map(one).collect() }
    }

    fn go(&self, a: [f32; 2], b: [f32; 2]) -> [f64; 2] {
        let x = b[0] - a[0];
        [(x - self.width * (x / self.width).round()) as f64, (b[1] - a[1]) as f64]
    }
    fn compare(&self, s: &mut State) {
        while s.looks.len() > 3 {
            s.looks.pop_front();
        }
        let [a, b, c] = match s.looks.make_contiguous() {
            [a, b, c] if a.picture + 2 == c.picture && b.dt > 0.0 && c.dt > 0.0 && c.picture > 60 => [&*a, &*b, &*c],
            _ => return,
        };
        s.pictures += 1;
        for ((a, d), e) in a.cells.iter().zip(&b.cells).zip(&c.cells) {
            if a.seed == 0 || a.seed != d.seed || a.seed != e.seed {
                continue;
            }
            for (sums, p) in [(&mut s.real, [a.real, d.real, e.real]), (&mut s.shown, [a.shown, d.shown, e.shown])] {
                let (one, two) = (self.go(p[0], p[1]), self.go(p[1], p[2]));
                let (v, w) = (one.map(|x| x / b.dt), two.map(|x| x / c.dt));
                sums.speed += w[0].hypot(w[1]);
                sums.change += (w[0] - v[0]).hypot(w[1] - v[1]);
                // A leap: more than its own radius in one picture, and out of nothing.
                let (before, now) = (one[0].hypot(one[1]), two[0].hypot(two[1]));
                sums.leaps += (now > e.radius as f64 && now > 3.0 * before) as u64;
            }
            let off = self.go(e.shown, e.real);
            s.behind += off[0].hypot(off[1]) / e.radius as f64;
            s.counted += 1;
        }
    }
}

fn report(s: &State) -> String {
    let n = s.counted.max(1) as f64;
    let mut t: Vec<f64> = s.times.iter().skip(60).copied().collect();
    t.sort_by(f64::total_cmp);
    let at = |q: f64| t.get((t.len() as f64 * q) as usize).copied().unwrap_or(0.0) * 1000.0;
    let mut text = format!("{} pictures compared, {} cells in each on average\n", s.pictures, s.counted / s.pictures.max(1));
    text += &format!("time between pictures: half within {:.1} ms, 99% within {:.1} ms, longest {:.1} ms\n", at(0.5), at(0.99), t.last().copied().unwrap_or(0.0) * 1000.0);
    for (name, v) in [("the cells themselves", &s.real), ("the picture", &s.shown)] {
        text += &format!("{name}: jerkiness {:.3}, average speed {:.2}, leaps in 10000: {:.2}\n", v.change / v.speed.max(1e-9), v.speed / n, v.leaps as f64 / n * 10_000.0);
    }
    text + &format!("the picture is {:.2} radii behind on average\n", s.behind / n)
}

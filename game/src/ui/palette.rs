//! The colours of the four kinds of life, also for eyes that see fewer colours.
use egui::Color32;
use std::sync::atomic::{AtomicU32, Ordering};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Palette {
    /// Every species has its own body colour.
    Species,
    /// For eyes that mix up red and green. Bodies have the colour of their kind.
    RedGreen,
    /// For eyes that mix up blue and yellow. Bodies have the colour of their kind.
    BlueYellow,
}
impl Palette {
    pub const ALL: [Palette; 3] = [Palette::Species, Palette::RedGreen, Palette::BlueYellow];
}

static NOW: AtomicU32 = AtomicU32::new(0);
pub fn palette() -> Palette {
    Palette::ALL[NOW.load(Ordering::Relaxed) as usize % Palette::ALL.len()]
}
pub fn set_palette(p: Palette) {
    NOW.store(p as u32, Ordering::Relaxed);
}

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}
/// Plants, grazers, hunters and simple cells in each palette. `kind_color` in draw.wgsl holds the same colours.
const COLORS: [[Color32; 4]; 3] = [
    [rgb(63, 240, 192), rgb(255, 216, 79), rgb(255, 98, 192), rgb(143, 134, 255)],
    [rgb(205, 245, 255), rgb(250, 195, 30), rgb(205, 70, 45), rgb(50, 125, 255)],
    // These differ in more than blue and yellow, so they can stay.
    [rgb(63, 240, 192), rgb(255, 216, 79), rgb(255, 98, 192), rgb(143, 134, 255)],
];

/// The colours of the chosen palette, to be used like a list.
pub struct Kinds;
impl std::ops::Index<usize> for Kinds {
    type Output = Color32;
    fn index(&self, n: usize) -> &Color32 {
        &COLORS[palette() as usize][n]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How each kind of eye sees linear light, after Machado, Oliveira and Fernandes (2009).
    const RED: [[f32; 3]; 3] = [[0.152286, 1.052583, -0.204868], [0.114503, 0.786281, 0.099216], [-0.003882, -0.048116, 1.051998]];
    const GREEN: [[f32; 3]; 3] = [[0.367322, 0.860646, -0.227968], [0.280085, 0.672501, 0.047413], [-0.01182, 0.04294, 0.968881]];
    const BLUE: [[f32; 3]; 3] = [[1.255528, -0.076749, -0.178779], [-0.078411, 0.930809, 0.147602], [0.004733, 0.691367, 0.3039]];

    fn times(m: [[f32; 3]; 3], v: [f32; 3]) -> [f32; 3] {
        m.map(|r| (r[0] * v[0] + r[1] * v[1] + r[2] * v[2]).clamp(0.0, 1.0))
    }
    /// A place in the colour space Oklab, where equal distances look equally different.
    fn seen(c: Color32, eye: [[f32; 3]; 3]) -> [f32; 3] {
        let light = [c.r(), c.g(), c.b()].map(|v| (v as f32 / 255.0).powf(2.2));
        let lms = [[0.41222, 0.53633, 0.05145], [0.2119, 0.6807, 0.1074], [0.0883, 0.28172, 0.62998]];
        let a = times(lms, times(eye, light)).map(f32::cbrt);
        [0.21045 * a[0] + 0.79362 * a[1] - 0.00407 * a[2], 1.978 * a[0] - 2.42859 * a[1] + 0.45059 * a[2], 0.0259 * a[0] + 0.78277 * a[1] - 0.80868 * a[2]]
    }
    fn nearest(p: Palette, eye: [[f32; 3]; 3]) -> f32 {
        let c = COLORS[p as usize].map(|c| seen(c, eye));
        let pairs = (0..4).flat_map(|a| (0..a).map(move |b| (a, b)));
        pairs.map(|(a, b)| (0..3).map(|n| (c[a][n] - c[b][n]).powi(2)).sum::<f32>().sqrt()).fold(9.0, f32::min)
    }

    #[test]
    fn kinds_stay_easy_to_tell_apart() {
        for (p, eye) in [(Palette::RedGreen, RED), (Palette::RedGreen, GREEN), (Palette::BlueYellow, BLUE)] {
            assert!(nearest(p, eye) > 0.17, "{p:?}: {}", nearest(p, eye));
        }
        assert!(nearest(Palette::Species, RED) < 0.12, "without a palette they would be hard to tell apart");
    }
}

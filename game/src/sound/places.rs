//! What makes the music of each part of the sea its own: chords, scale, pace and instruments.
use super::{tone::Tone, Place};

pub struct Chord {
    pub bass: f32,
    pub notes: [f32; 5],
    /// Chords that can follow in bright times, then in dark ones.
    pub next: [&'static [usize]; 2],
}
const fn chord(bass: f32, notes: [f32; 5], bright: &'static [usize], dark: &'static [usize]) -> Chord {
    Chord { bass, notes, next: [bright, dark] }
}

/// How loud something is on each eighth of a chord.
pub type Beats = [f32; 16];
const NONE: Beats = [0.0; 16];
/// The drum of danger. It joins the music of any place.
pub const ALARM: Beats = [1.0, 0.0, 0.0, 0.6, 0.0, 0.0, 0.0, 0.0, 0.9, 0.0, 0.0, 0.55, 0.0, 0.4, 0.0, 0.0];

pub struct Style {
    /// Seconds for an eighth note.
    pub eighth: f32,
    pub chords: &'static [Chord],
    /// Where the music begins, and rests when nothing lives.
    pub home: usize,
    /// Five rising notes that sit well on every chord.
    pub scale: [f32; 5],
    /// Who plays the tune of the plants, the walk of the grazers and the glints of the simple cells.
    pub lead: Tone,
    pub low: Tone,
    pub glint: Tone,
    /// Steps by which the tune is higher or lower, and how many of its notes are played.
    pub lift: i32,
    pub notes: f32,
    pub walk: Beats,
    pub drum: Beats,
    /// A slow voice above it all: the instrument, how loud, and how often.
    pub song: (Tone, f32, f32),
    /// Eighths until the walls answer the tune, or 0.
    pub answer: f32,
    /// How bright the strings are, and how loud.
    pub bright: f32,
    pub strings: f32,
    pub echo: f32,
}
impl Style {
    pub fn step(&self, n: i32) -> f32 {
        self.scale[n.rem_euclid(5) as usize] + 12.0 * n.div_euclid(5) as f32
    }
}

pub fn style(p: Place) -> &'static Style {
    match p {
        Place::Open => &OPEN,
        Place::Shallows => &SHALLOWS,
        Place::Deep => &DEEP,
        Place::Vents => &VENTS,
        Place::Ice => &ICE,
        Place::Brine => &BRINE,
        Place::Caves => &CAVES,
        Place::Menu => &MENU,
    }
}

/// Wide and calm, in D major.
static OPEN: Style = Style {
    eighth: 0.46,
    chords: &[
        chord(38.0, [54.0, 57.0, 61.0, 64.0, 69.0], &[1, 2, 4, 7], &[1, 2]), // D, open
        chord(43.0, [55.0, 59.0, 62.0, 66.0, 69.0], &[0, 4, 6, 3], &[2, 3]), // G
        chord(35.0, [54.0, 57.0, 62.0, 64.0, 69.0], &[1, 3, 7], &[1, 3, 5]), // B minor
        chord(40.0, [55.0, 59.0, 62.0, 66.0, 71.0], &[4, 1, 7], &[2, 5]),    // E minor
        chord(45.0, [55.0, 59.0, 62.0, 64.0, 69.0], &[0, 1, 6], &[2, 1]),    // A, waiting
        chord(42.0, [57.0, 61.0, 64.0, 66.0, 73.0], &[1, 2], &[1, 2]),       // F sharp minor
        chord(42.0, [57.0, 62.0, 64.0, 69.0, 74.0], &[1, 3, 7], &[2, 1]),    // D over F sharp
        chord(43.0, [59.0, 61.0, 66.0, 69.0, 73.0], &[0, 4, 6], &[2, 5]),    // G, floating
    ],
    home: 2,
    scale: [62.0, 64.0, 66.0, 69.0, 71.0],
    lead: Tone::Harp,
    low: Tone::Wood,
    glint: Tone::Glass,
    lift: 0,
    notes: 1.0,
    walk: [1.0, 0.0, 0.0, 0.7, 0.0, 0.0, 0.8, 0.0, 0.0, 0.6, 0.0, 0.0, 0.9, 0.0, 0.5, 0.0],
    drum: NONE,
    song: (Tone::Flute, 0.05, 0.3),
    answer: 0.0,
    bright: 1.0,
    strings: 1.0,
    echo: 0.42,
};
/// Sunlight on sand: quick and bright, in A major.
static SHALLOWS: Style = Style {
    eighth: 0.31,
    chords: &[
        chord(45.0, [57.0, 61.0, 64.0, 69.0, 71.0], &[1, 2, 3], &[2, 1]), // A
        chord(38.0, [57.0, 62.0, 66.0, 69.0, 73.0], &[0, 3, 3], &[2, 3]), // D
        chord(42.0, [57.0, 61.0, 64.0, 66.0, 73.0], &[1, 3], &[1]),       // F sharp minor
        chord(40.0, [59.0, 64.0, 66.0, 68.0, 71.0], &[0, 0, 2], &[2]),    // E
    ],
    home: 2,
    scale: [64.0, 66.0, 69.0, 71.0, 73.0],
    lead: Tone::Thumb,
    low: Tone::Harp,
    glint: Tone::Glass,
    lift: 1,
    notes: 0.95,
    walk: [1.0, 0.0, 0.6, 0.0, 0.8, 0.0, 0.6, 0.5, 0.9, 0.0, 0.6, 0.0, 0.8, 0.0, 0.7, 0.4],
    drum: NONE,
    song: (Tone::Flute, 0.085, 0.75),
    answer: 0.0,
    bright: 1.35,
    strings: 0.7,
    echo: 0.3,
};
/// Hardly any light: slow and low, in B minor, with voices far away and a heartbeat.
static DEEP: Style = Style {
    eighth: 0.62,
    chords: &[
        chord(35.0, [54.0, 59.0, 61.0, 62.0, 66.0], &[1, 2], &[2, 3]), // B minor
        chord(31.0, [55.0, 59.0, 62.0, 66.0, 69.0], &[0, 2], &[0]),    // G
        chord(40.0, [55.0, 59.0, 62.0, 66.0, 71.0], &[0, 3], &[0, 3]), // E minor
        chord(30.0, [54.0, 57.0, 61.0, 64.0, 69.0], &[1, 0], &[0]),    // F sharp minor
    ],
    home: 0,
    scale: [59.0, 62.0, 64.0, 66.0, 69.0],
    lead: Tone::Bell,
    low: Tone::Harp,
    glint: Tone::Glass,
    lift: -1,
    notes: 0.42,
    walk: [0.0, 0.0, 0.0, 0.0, 0.7, 0.0, 0.0, 0.0, 0.0, 0.0, 0.6, 0.0, 0.0, 0.0, 0.0, 0.0],
    drum: [0.8, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.7, 0.45, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    song: (Tone::Choir, 0.075, 1.0),
    answer: 0.0,
    bright: 0.6,
    strings: 0.85,
    echo: 0.62,
};
/// Heat from below: wood and drums that never quite rest, in E with a dark second step.
static VENTS: Style = Style {
    eighth: 0.27,
    chords: &[
        chord(40.0, [55.0, 59.0, 64.0, 67.0, 71.0], &[1, 2, 3], &[1]), // E minor
        chord(41.0, [57.0, 60.0, 64.0, 67.0, 72.0], &[0, 0, 4], &[0]), // F
        chord(38.0, [57.0, 62.0, 64.0, 69.0, 74.0], &[0, 1], &[1]),    // D minor, without its third
        chord(45.0, [57.0, 60.0, 64.0, 67.0, 71.0], &[1, 4], &[0, 1]), // A minor
        chord(43.0, [55.0, 59.0, 62.0, 67.0, 74.0], &[0, 3], &[1]),    // G
    ],
    home: 0,
    scale: [64.0, 67.0, 69.0, 71.0, 74.0],
    lead: Tone::Wood,
    low: Tone::Wood,
    glint: Tone::Bell,
    lift: -2,
    notes: 0.8,
    walk: [1.0, 0.0, 0.6, 0.6, 0.0, 0.8, 0.0, 0.6, 1.0, 0.0, 0.6, 0.0, 0.7, 0.6, 0.0, 0.7],
    drum: [1.0, 0.0, 0.0, 0.35, 0.0, 0.0, 0.7, 0.0, 0.85, 0.0, 0.35, 0.0, 0.0, 0.7, 0.0, 0.3],
    song: (Tone::Cello, 0.06, 0.45),
    answer: 0.0,
    bright: 0.8,
    strings: 0.6,
    echo: 0.32,
};
/// Clear and still: glass and bells, in E major.
static ICE: Style = Style {
    eighth: 0.52,
    chords: &[
        chord(40.0, [56.0, 59.0, 63.0, 66.0, 71.0], &[1, 2, 3], &[2]), // E
        chord(45.0, [56.0, 61.0, 64.0, 68.0, 71.0], &[0, 2], &[2, 3]), // A
        chord(37.0, [56.0, 59.0, 64.0, 68.0, 75.0], &[1, 3], &[1, 3]), // C sharp minor
        chord(42.0, [57.0, 61.0, 64.0, 68.0, 71.0], &[0, 1], &[2]),    // F sharp minor
    ],
    home: 2,
    scale: [64.0, 66.0, 68.0, 71.0, 73.0],
    lead: Tone::Glass,
    low: Tone::Bell,
    glint: Tone::Glass,
    lift: 3,
    notes: 0.7,
    walk: [0.7, 0.0, 0.0, 0.0, 0.0, 0.0, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.6, 0.0, 0.0, 0.0],
    drum: NONE,
    song: (Tone::Choir, 0.05, 0.6),
    answer: 0.0,
    bright: 1.5,
    strings: 0.65,
    echo: 0.6,
};
/// Strange still pools: C with a raised fourth, so it never feels at home.
static BRINE: Style = Style {
    eighth: 0.5,
    chords: &[
        chord(36.0, [55.0, 59.0, 64.0, 66.0, 71.0], &[1, 2], &[1, 3]), // C, floating
        chord(36.0, [57.0, 62.0, 66.0, 69.0, 74.0], &[0, 3], &[0]),    // D over C
        chord(40.0, [55.0, 59.0, 62.0, 66.0, 71.0], &[0, 3], &[3]),    // E minor
        chord(35.0, [54.0, 57.0, 62.0, 66.0, 69.0], &[0, 2], &[0]),    // B minor
    ],
    home: 0,
    scale: [64.0, 66.0, 69.0, 71.0, 74.0],
    lead: Tone::Bell,
    low: Tone::Thumb,
    glint: Tone::Glass,
    lift: 0,
    notes: 0.55,
    walk: [0.8, 0.0, 0.0, 0.0, 0.0, 0.7, 0.0, 0.0, 0.0, 0.0, 0.8, 0.0, 0.0, 0.0, 0.0, 0.0],
    drum: NONE,
    song: (Tone::Choir, 0.065, 0.85),
    answer: 2.0,
    bright: 0.75,
    strings: 1.0,
    echo: 0.55,
};
/// Walls that answer: each note comes back twice, in A minor with a bright sixth.
static CAVES: Style = Style {
    eighth: 0.42,
    chords: &[
        chord(45.0, [57.0, 60.0, 64.0, 67.0, 71.0], &[1, 2, 3], &[2]), // A minor
        chord(38.0, [54.0, 57.0, 60.0, 64.0, 69.0], &[0, 3], &[0]),    // D
        chord(40.0, [55.0, 59.0, 62.0, 67.0, 71.0], &[0, 1], &[0, 3]), // E minor
        chord(36.0, [55.0, 59.0, 64.0, 67.0, 72.0], &[1, 0], &[2]),    // C
    ],
    home: 0,
    scale: [60.0, 62.0, 64.0, 67.0, 69.0],
    lead: Tone::Thumb,
    low: Tone::Wood,
    glint: Tone::Bell,
    lift: 0,
    notes: 0.55,
    walk: [0.9, 0.0, 0.0, 0.0, 0.0, 0.0, 0.7, 0.0, 0.0, 0.0, 0.6, 0.0, 0.0, 0.0, 0.0, 0.0],
    drum: [0.55, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.4, 0.0, 0.0, 0.0, 0.0, 0.0],
    song: (Tone::Flute, 0.07, 0.6),
    answer: 3.0,
    bright: 0.8,
    strings: 0.6,
    echo: 0.7,
};
/// The song of the game itself, on a piano, in G major. Its chords come in a fixed order.
static MENU: Style = Style {
    eighth: 0.36,
    chords: &[
        chord(43.0, [55.0, 59.0, 62.0, 66.0, 69.0], &[1], &[1]), // G
        chord(40.0, [55.0, 59.0, 62.0, 64.0, 71.0], &[2], &[2]), // E minor
        chord(36.0, [55.0, 59.0, 60.0, 64.0, 67.0], &[3], &[3]), // C
        chord(38.0, [54.0, 57.0, 62.0, 64.0, 69.0], &[4], &[4]), // D
        chord(43.0, [55.0, 59.0, 62.0, 67.0, 71.0], &[5], &[5]), // G
        chord(40.0, [55.0, 59.0, 62.0, 64.0, 71.0], &[6], &[6]), // E minor
        chord(36.0, [55.0, 60.0, 62.0, 64.0, 67.0], &[7], &[7]), // C
        chord(38.0, [54.0, 57.0, 60.0, 62.0, 69.0], &[0], &[0]), // D
    ],
    home: 0,
    scale: [62.0, 64.0, 67.0, 69.0, 71.0],
    lead: Tone::Piano,
    low: Tone::Piano,
    glint: Tone::Glass,
    lift: 0,
    notes: 1.0,
    walk: NONE,
    drum: NONE,
    song: (Tone::Choir, 0.03, 0.4),
    answer: 0.0,
    bright: 1.0,
    strings: 0.55,
    echo: 0.4,
};
const R: i32 = i32::MIN;
/// The melody of the menu for its eight chords: steps on the scale, and rests.
#[rustfmt::skip]
pub const SONG: [[i32; 16]; 8] = [
    [4, R, R, 5, 4, R, 2, R, 3, R, R, R, 2, R, R, R],
    [1, R, R, 2, 4, R, R, R, 3, R, 2, R, 1, R, R, R],
    [2, R, R, 4, 6, R, 5, R, 4, R, R, R, 3, R, 2, R],
    [3, R, R, R, 5, R, R, 4, 3, R, R, R, R, R, R, R],
    [7, R, R, 6, 5, R, 4, R, 5, R, R, R, 2, R, 4, R],
    [6, R, R, 5, 4, R, R, R, 2, R, 3, R, 4, R, R, R],
    [5, R, R, 4, 3, R, 2, R, 1, R, R, 2, 3, R, R, R],
    [5, R, R, R, 3, R, R, R, 1, R, R, R, R, R, R, R],
];
pub fn melody(chord: usize, beat: usize) -> Option<i32> {
    Some(SONG[chord % 8][beat % 16]).filter(|n| *n != R)
}

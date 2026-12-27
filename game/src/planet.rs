//! Planets: what kind of world the sea lies on. Each has its own sun, sky, air and weather.

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Planet {
    #[default]
    Blue,
    IceMoon,
    Methane,
    RedSun,
    TwinSuns,
    Fire,
    Storms,
    Young,
    Wanderer,
    Snowball,
    Hothouse,
    Sour,
    Pulsar,
    Thick,
    White,
    Slow,
    Hydrogen,
    Flares,
}
/// What makes a planet different from the blue one, where all of these are 1 and the air is as at the beginning of a world.
#[derive(Clone, Copy, Debug)]
pub struct Traits {
    pub sun: f32,
    pub warmth: f32,
    /// Harsh light.
    pub uv: f32,
    pub tides: f32,
    /// How often there are storms and eruptions.
    pub storms: f64,
    pub fire: f64,
    /// How far its usual weather is on the way to an ice age, or to a warm age below 0.
    pub ice: f64,
    /// Carbon dioxide, oxygen and methane in the air, against the blue planet.
    pub air: [f32; 3],
    /// How many times faster it turns, and how much more often genes change because of its rays.
    pub turn: f64,
    pub rays: f32,
}
impl Planet {
    pub const ALL: [Self; 18] = [Self::Blue, Self::IceMoon, Self::Methane, Self::RedSun, Self::TwinSuns, Self::Fire, Self::Storms, Self::Young, Self::Wanderer, Self::Snowball, Self::Hothouse, Self::Sour, Self::Pulsar, Self::Thick, Self::White, Self::Slow, Self::Hydrogen, Self::Flares];
    pub fn words(self) -> (&'static str, &'static str) {
        match self {
            Self::Blue => ("Blue planet", "A sun, a moon and four seasons, much like on Earth"),
            Self::IceMoon => ("Ice moon", "A small, far sun and much ice. A giant planet hangs in the sky, and its pull makes strong tides"),
            Self::Methane => ("Orange haze", "Thick air full of methane, little oxygen and dim light. The haze keeps harsh light out"),
            Self::RedSun => ("Red sun", "The sun never moves. One side of the sea has eternal day, the other eternal night"),
            Self::TwinSuns => ("Twin suns", "Two suns, bright and warm. Their harsh light burns whoever stays near the surface"),
            Self::Fire => ("Young fire", "Volcanoes break out again and again, and the air holds much carbon dioxide and little oxygen"),
            Self::Storms => ("Three moons", "Three moons pull at the water. Tides are strong, and one storm follows another"),
            Self::Young => ("Young Earth", "A day lasts only a third as long, and the near moon pulls up giant tides. Volcanoes, hardly any oxygen. After the moon was born, a day on Earth had about 5 hours"),
            Self::Wanderer => ("Wanderer", "A planet without a sun. Only hot vents feed life in the endless night, so plants die out. Such lost planets drift through our galaxy in billions"),
            Self::Snowball => ("Snowball", "Locked in an ice age. Life holds out where it is a little warmer. The Earth froze over like this about 700 million years ago"),
            Self::Hothouse => ("Hothouse", "Water as warm as a bath, up to the poles. Only those who love heat feel well. 90 million years ago, forests grew near the South Pole"),
            Self::Sour => ("Sour world", "Air full of carbon dioxide turns the water sour. It feeds plants, but dissolves shells and chalk"),
            Self::Pulsar => ("Pulsar", "Rays from a dead star change genes six times as often. The first planets ever found outside our solar system circle such a star"),
            Self::Thick => ("Thick air", "Twice as much oxygen. Everyone has breath to spare, but it wears cells out faster. With such air, dragonflies on Earth grew as large as crows"),
            Self::White => ("White sun", "A huge hot star. Its harsh light kills near the surface, so life hides in the deep blue"),
            Self::Slow => ("Slow world", "A day lasts four times as long. Whoever saves sugar for the long night sees the morning. Venus turns so slowly that its day is longer than its year"),
            Self::Hydrogen => ("Hydrogen sky", "A warm, dim sea under a thick sky of hydrogen, which lets little harsh light through. Astronomers think the planet K2-18 b could be like that"),
            Self::Flares => ("Flare star", "A small red star that bursts out again and again. Its rays change genes three times as often, and its pull makes strong tides. Our nearest neighbour, Proxima Centauri, does this"),
        }
    }
    pub fn traits(self) -> Traits {
        let blue = Traits { sun: 1.0, warmth: 1.0, uv: 1.0, tides: 1.0, storms: 1.0, fire: 1.0, ice: 0.0, air: [1.0, 1.0, 0.0], turn: 1.0, rays: 1.0 };
        match self {
            Self::Blue => blue,
            Self::IceMoon => Traits { sun: 0.55, warmth: 0.93, uv: 0.4, tides: 2.8, storms: 0.4, ice: 0.7, ..blue },
            Self::Methane => Traits { sun: 0.6, warmth: 0.95, uv: 0.15, air: [1.0, 0.35, 1.0], ..blue },
            // Half of the sea gets none of its light.
            Self::RedSun => Traits { sun: 1.3, uv: 0.6, tides: 0.4, ..blue },
            Self::TwinSuns => Traits { sun: 1.45, warmth: 1.1, uv: 2.6, ice: -0.35, ..blue },
            Self::Fire => Traits { sun: 0.8, warmth: 1.1, fire: 6.0, ice: -0.3, air: [1.8, 0.4, 0.1], ..blue },
            Self::Storms => Traits { sun: 0.9, tides: 2.8, storms: 4.5, ..blue },
            Self::Young => Traits { sun: 0.8, warmth: 1.06, uv: 2.0, tides: 3.0, storms: 1.6, fire: 2.5, air: [1.6, 0.3, 0.3], turn: 3.0, ..blue },
            Self::Wanderer => Traits { sun: 0.03, warmth: 0.9, uv: 0.0, tides: 0.6, storms: 0.3, fire: 3.0, ice: 0.6, ..blue },
            Self::Snowball => Traits { sun: 0.75, warmth: 0.9, storms: 0.7, ice: 1.0, ..blue },
            Self::Hothouse => Traits { sun: 1.1, warmth: 1.2, storms: 1.8, ice: -0.8, air: [1.7, 0.85, 0.1], ..blue },
            Self::Sour => Traits { sun: 1.0, warmth: 1.05, fire: 1.5, air: [5.5, 0.7, 0.0], ..blue },
            Self::Pulsar => Traits { sun: 0.75, uv: 3.2, rays: 6.0, ..blue },
            Self::Thick => Traits { sun: 1.1, uv: 0.5, air: [0.7, 2.0, 0.0], ..blue },
            Self::White => Traits { sun: 1.6, warmth: 1.03, uv: 5.0, ..blue },
            Self::Slow => Traits { warmth: 1.02, tides: 0.5, storms: 0.6, turn: 0.25, ..blue },
            Self::Hydrogen => Traits { sun: 0.55, warmth: 1.14, uv: 0.1, storms: 0.7, ice: -0.5, air: [1.3, 0.5, 0.6], ..blue },
            Self::Flares => Traits { sun: 0.85, warmth: 0.98, uv: 2.6, tides: 2.2, rays: 3.0, ..blue },
        }
    }
    /// Light, hour and season there, before the weather.
    pub fn sky(self, age: f64) -> crate::world::Sky {
        let turn = self.traits().turn;
        let mut year = crate::world::Sky::at(age);
        // Stars brighten as they grow old. The young sun gave about a third less light than ours does today.
        let grown = 0.96 + 0.08 * (1.0 - (-age / 72_000.0).exp()) as f32;
        year.day *= grown;
        if turn == 1.0 {
            return year;
        }
        // The hours run faster, but the seasons don't. A world always begins on a spring morning.
        let fast = crate::world::Sky::at(age * turn);
        let mean = crate::world::Sky::sunny(age) / crate::world::Sky::sunny(age * turn);
        crate::world::Sky { day: fast.day * mean * grown, hour: fast.hour, night: fast.night, date: fast.date, ..year }
    }
    /// Whether the sun always stands over the same place.
    pub fn still(self) -> bool {
        self == Self::RedSun
    }
}
/// How much light reaches the surface where the sun never moves, `off` turns around the planet from the place right below it.
pub fn lit(off: f32) -> f32 {
    let high = (off * std::f32::consts::TAU).cos();
    let t = ((high + 0.35) / 0.95).clamp(0.0, 1.0);
    0.03 + 0.97 * t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn planets_differ_but_stay_within_what_cells_bear() {
        for p in Planet::ALL {
            let t = p.traits();
            assert!((0.9..=1.2).contains(&t.warmth) && t.sun <= 1.6 && t.air[1] >= 0.3, "{p:?}");
            let mean = (0..20_000).map(|n| p.sky(n as f64 * 0.7).day).sum::<f32>() / 20_000.0;
            assert!((0.9..=1.1).contains(&mean), "{p:?} {mean}");
        }
        assert!(lit(0.0) > 0.99 && lit(0.5) < 0.05);
    }
}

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
}
impl Planet {
    pub const ALL: [Self; 7] = [Self::Blue, Self::IceMoon, Self::Methane, Self::RedSun, Self::TwinSuns, Self::Fire, Self::Storms];
    pub fn words(self) -> (&'static str, &'static str) {
        match self {
            Self::Blue => ("Blue planet", "A sun, a moon and four seasons, much like on Earth"),
            Self::IceMoon => ("Ice moon", "A small, far sun and much ice. A giant planet hangs in the sky, and its pull makes strong tides"),
            Self::Methane => ("Orange haze", "Thick air full of methane, little oxygen and dim light. The haze keeps harsh light out"),
            Self::RedSun => ("Red sun", "The sun never moves. One side of the sea has eternal day, the other eternal night"),
            Self::TwinSuns => ("Twin suns", "Two suns, bright and warm. Their harsh light burns whoever stays near the surface"),
            Self::Fire => ("Young fire", "Volcanoes break out again and again, and the air holds much carbon dioxide and little oxygen"),
            Self::Storms => ("Three moons", "Three moons pull at the water. Tides are strong, and one storm follows another"),
        }
    }
    pub fn traits(self) -> Traits {
        let blue = Traits { sun: 1.0, warmth: 1.0, uv: 1.0, tides: 1.0, storms: 1.0, fire: 1.0, ice: 0.0, air: [1.0, 1.0, 0.0] };
        match self {
            Self::Blue => blue,
            Self::IceMoon => Traits { sun: 0.72, warmth: 0.96, uv: 0.5, tides: 1.8, storms: 0.4, ice: 0.6, ..blue },
            Self::Methane => Traits { sun: 0.75, warmth: 0.97, uv: 0.35, air: [0.9, 0.45, 0.35], ..blue },
            // Half of the sea gets none of its light.
            Self::RedSun => Traits { sun: 1.25, uv: 0.7, tides: 0.5, ..blue },
            Self::TwinSuns => Traits { sun: 1.2, warmth: 1.04, uv: 1.5, ice: -0.25, ..blue },
            Self::Fire => Traits { sun: 0.9, warmth: 1.05, fire: 3.0, ice: -0.3, air: [1.35, 0.5, 0.0], ..blue },
            Self::Storms => Traits { sun: 0.95, tides: 2.0, storms: 2.6, ..blue },
        }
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
            assert!((0.9..=1.1).contains(&t.warmth) && (0.6..=1.4).contains(&t.sun) && t.air[1] > 0.3, "{p:?}");
        }
        assert!(lit(0.0) > 0.99 && lit(0.5) < 0.05);
    }
}

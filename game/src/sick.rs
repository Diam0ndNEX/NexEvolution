//! Viruses: which families there are, what each does to a cell, and what is known about them. The rules are in life.wgsl.
use crate::lang::german;

pub struct Family {
    pub name: [&'static str; 2],
    /// What the player sees on a sick cell.
    pub signs: [&'static str; 2],
    /// What it does.
    pub about: [&'static str; 2],
    /// What is known from real life.
    pub fact: [&'static str; 2],
}

/// How many cells of each the player can look at is up to the sea. The order is that of `family` in common.wgsl.
#[rustfmt::skip]
pub const FAMILIES: [Family; 6] = [
    Family {
        name: ["Light thieves", "Lichtdiebe"],
        signs: ["Pale with spots, but its chloroplasts work harder than ever", "Blass mit Flecken, aber ihre Chloroplasten arbeiten mehr als je zuvor"],
        about: ["They bring genes for photosynthesis along, so that light pays for the new viruses. The illness goes fast", "Sie bringen Gene für die Fotosynthese mit, damit das Licht die neuen Viren bezahlt. Die Krankheit verläuft schnell"],
        fact: ["Real viruses of blue-green algae carry genes for photosynthesis that they once took from their hosts", "Echte Viren von Blaualgen tragen Gene für die Fotosynthese, die sie einst ihren Wirten abgenommen haben"],
    },
    Family {
        name: ["Leakers", "Schleicher"],
        signs: ["Stays spotted and weak for the rest of its life, with a trail of viruses behind it", "Bleibt ihr Leben lang fleckig und schwach und zieht eine Spur aus Viren hinter sich her"],
        about: ["They don't burst the cell. New ones slip out through its skin all the time, and its daughters are ill as well", "Sie lassen die Zelle nicht platzen. Ständig schlüpfen neue durch ihre Haut, und auch ihre Töchter sind krank"],
        fact: ["Thread-shaped viruses such as M13 leave living bacteria through the skin without killing them", "Fadenförmige Viren wie M13 verlassen lebende Bakterien durch die Haut, ohne sie zu töten"],
    },
    Family {
        name: ["Giants", "Riesen"],
        signs: ["Swells and fades slowly, for a long time, then releases a huge swarm", "Schwillt lange und langsam an, verblasst und setzt dann einen riesigen Schwarm frei"],
        about: ["They only get into large cells and take more than twice as long, but twice as many come out", "Sie dringen nur in große Zellen ein und brauchen mehr als doppelt so lange, dafür kommen doppelt so viele heraus"],
        fact: ["The mimivirus of amoebas is so large that it was taken for a bacterium for years", "Das Mimivirus der Amöben ist so groß, dass man es jahrelang für ein Bakterium hielt"],
    },
    Family {
        name: ["Lancers", "Stecher"],
        signs: ["Spots spread, the skin begins to glow and tremble, then it bursts", "Flecken breiten sich aus, die Haut beginnt zu leuchten und zu zittern, dann platzt sie"],
        about: ["The plain kind: they get in, copy themselves until the cell is full, and burst it. They cut up its DNA for that, so its nucleus shrinks and goes dark, and in a starving cell they take longer", "Die schlichte Art: Sie dringen ein, vermehren sich, bis die Zelle voll ist, und lassen sie platzen. Dafür zerschneiden sie ihre DNA, sodass der Kern schrumpft und dunkel wird, und in einer hungernden Zelle brauchen sie länger"],
        fact: ["The virus T4 lands on its legs and injects its DNA like a syringe. It can burst a bacterium after about 25 minutes", "Das Virus T4 landet auf seinen Beinen und spritzt seine DNA ein wie eine Spritze. Nach etwa 25 Minuten kann es ein Bakterium platzen lassen"],
    },
    Family {
        name: ["Sleepers", "Schläfer"],
        signs: ["Nothing to see, until heat, cold, hunger or broken DNA wake them", "Nichts zu sehen, bis Hitze, Kälte, Hunger oder kaputte DNA sie wecken"],
        about: ["Most of them hide in the DNA and are passed on to the daughters. While they sleep, they keep viruses like them out. Some give a bacterium venom and the antidote to it", "Die meisten verstecken sich in der DNA und gehen an die Töchter über. Solange sie schlafen, halten sie ähnliche Viren fern. Manche schenken einem Bakterium Gift und das Gegenmittel dazu"],
        fact: ["The virus lambda sleeps in gut bacteria until harsh light damages their DNA. The poison of cholera comes from such a virus. About 8% of our own DNA comes from old viruses", "Das Virus Lambda schläft in Darmbakterien, bis hartes Licht deren DNA schädigt. Auch das Gift der Cholera stammt von so einem Virus. Etwa 8 % unserer eigenen DNA stammen von alten Viren"],
    },
    Family {
        name: ["Sinkers", "Senker"],
        signs: ["Sinks deeper and deeper, full of spots, and bursts in the dark", "Sinkt voller Flecken immer tiefer und platzt im Dunkeln"],
        about: ["Sick cells grow heavy and sink. They bring their viruses, and food, down to the deep", "Kranke Zellen werden schwer und sinken. So bringen sie ihre Viren und Nahrung in die Tiefe"],
        fact: ["Algae blooms hit by viruses get sticky and sink, which carries carbon to the bottom of the sea", "Algenblüten, die von Viren befallen sind, verkleben und sinken und bringen so Kohlenstoff auf den Meeresgrund"],
    },
];

/// The family of a virus that fits this mark.
pub fn family(strain: f32) -> &'static Family {
    &FAMILIES[((strain.max(0.0) * 6.0) as usize).min(5)]
}
/// The colour that its cells and its free viruses have, the same as `strain_color` in food.wgsl.
pub fn color(strain: f32) -> egui::Color32 {
    let h = (strain * 0.83 + 0.72).fract();
    let one = |shift: f32, own: f32| {
        let c = 0.5 + 0.5 * (std::f32::consts::TAU * (h + shift)).cos();
        let v = c * c * 1.3 + 0.02;
        ((v + (own - v) * 0.35).powf(1.0 / 2.2) * 255.0) as u8
    };
    egui::Color32::from_rgb(one(0.0, 0.9), one(0.33, 0.35), one(0.67, 0.75))
}
pub fn say(words: &[&'static str; 2]) -> &'static str {
    words[german() as usize]
}

#[test]
fn every_mark_has_a_family() {
    for (strain, n) in [(-0.1, 0), (0.0, 0), (0.2, 1), (0.4, 2), (0.5, 3), (0.7, 4), (0.9, 5), (1.0, 5)] {
        assert_eq!(family(strain).name, FAMILIES[n].name);
    }
}

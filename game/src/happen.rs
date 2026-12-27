//! Things that befall a sea now and then: how often, for how long, what they do, and all words about them in English and German.
//! The player can call each of them. The older events, such as storms and ice ages, are in nature.rs.
use crate::lang::german;
use crate::tree;

/// A place in the sea where something goes on, round and fading toward its edge.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Zone {
    /// The middle, from 0 to 1 across and down or else counted in patches, and how far it reaches as a share of the width of the sea.
    pub at: [f32; 2],
    pub in_patches: bool,
    pub size: f32,
    /// How fast the water runs around the middle, in units a second.
    pub spin: f32,
    /// How much warmer it is: 0.05 is a degree.
    pub heat: f32,
    /// Gas from the ground and food, about 1 for much of it.
    pub methane: f32,
    pub sulfide: f32,
    pub food: f32,
}
/// How many places the shaders look at. The strongest ones count.
pub const ZONES: usize = 4;

pub const HEAT: usize = 0;
pub const COLD: usize = 1;
pub const GAS: usize = 2;
pub const BLACK: usize = 3;
pub const WHIRL: usize = 4;
pub const COMET: usize = 5;
pub const FLARE: usize = 6;
pub const PLAGUE: usize = 7;
pub const DUST: usize = 8;
pub const WAVE: usize = 9;

/// The places of a moment as the shaders want them, in world units: the middle, the reach and the spin, then heat, methane,
/// sulfide and food.
pub fn laid(zones: &[Zone; ZONES], [wide, high]: [f32; 2]) -> [[[f32; 4]; ZONES]; 2] {
    let at = |z: &Zone| if z.in_patches { z.at.map(|v| v * 2.0) } else { [z.at[0] * wide, z.at[1] * high] };
    [zones.map(|z| [at(&z)[0], at(&z)[1], if z.size > 0.0 { (z.size * wide).max(12.0) } else { 0.0 }, z.spin]), zones.map(|z| [z.heat, z.methane, z.sulfide, z.food])]
}

type Words = [&'static str; 2];
pub struct Happen {
    /// Seconds between two of them at the normal pace, and how long one lasts.
    pub every: f64,
    pub lasts: f64,
    /// It concerns the whole sea, so there is no place to choose.
    pub whole: bool,
    pub color: [u8; 3],
    pub name: Words,
    /// What it does, then what is good and what is bad about it.
    pub about: Words,
    pub good: Words,
    pub bad: Words,
    /// In the history, by itself and called by the player.
    pub deed: Words,
    pub called: Words,
    /// What the narrator says.
    pub told: Words,
    /// The headline and the text in the newspaper.
    pub head: Words,
    pub news: Words,
}
impl Happen {
    /// The numbers of the event itself and of the player's call for it, see tree.rs.
    pub fn of(what: u32) -> Option<(usize, &'static Self)> {
        let i = what.checked_sub(if what >= tree::CALL_HAPPEN { tree::CALL_HAPPEN } else { tree::HAPPEN })? as usize;
        ALL.get(i).map(|h| (i, h))
    }
}
pub fn say(w: Words) -> &'static str {
    w[german() as usize]
}
/// What it does with what is good and bad about it, line by line.
pub fn about(h: &Happen) -> String {
    format!("{}\n+  {}\n\u{2212}  {}", say(h.about), say(h.good), say(h.bad))
}

#[rustfmt::skip]
pub const ALL: [Happen; 10] = [
    Happen { every: 2200.0, lasts: 420.0, whole: false, color: [240, 132, 74],
        name: ["Heat wave", "Hitzewelle"],
        about: ["Click where the upper water shall get up to 12 degrees warmer. A real one in the Pacific, called the Blob, lasted for years", "Klicke, wo das obere Wasser bis zu 12 Grad wärmer werden soll. Eine echte im Pazifik, der Blob, dauerte Jahre"],
        good: ["Whoever likes warmth grows faster, and new species come in from the tropics", "Wer Wärme mag, wächst schneller, und neue Arten kommen aus den Tropen"],
        bad: ["Chloroplasts fail first, then whole cells die, and the water holds less oxygen", "Zuerst versagen die Chloroplasten, dann sterben ganze Zellen, und das Wasser hält weniger Sauerstoff"],
        deed: ["A heat wave settles over the sea", "Eine Hitzewelle legt sich über das Meer"], called: ["You bring a heat wave", "Du bringst eine Hitzewelle"],
        told: ["The upper water is heating up. Algae go pale first. Whoever can should leave.", "Das obere Wasser heizt sich auf. Zuerst werden die Algen blass. Wer kann, sollte gehen."],
        head: ["Bath water, now for everyone", "Badewasser, jetzt für alle"],
        news: ["Part of the sea has become twelve degrees warmer. Holidaymakers are pleased, residents less so. Plants are advised to stay in the shade, which they are.", "Ein Teil des Meeres ist zwölf Grad wärmer geworden. Urlauber freuen sich, Anwohner weniger. Pflanzen wird geraten, im Schatten zu bleiben, den sie selbst werfen."] },
    Happen { every: 2700.0, lasts: 420.0, whole: false, color: [130, 190, 240],
        name: ["Cold spell", "Kälteeinbruch"],
        about: ["Click where the upper water shall get up to 12 degrees colder", "Klicke, wo das obere Wasser bis zu 12 Grad kälter werden soll"],
        good: ["Cold water sinks and stirs up food, and it holds more oxygen", "Kaltes Wasser sinkt und wirbelt Nahrung auf, und es hält mehr Sauerstoff"],
        bad: ["Everything slows down, and tropical cells freeze", "Alles wird langsamer, und tropische Zellen erfrieren"],
        deed: ["Icy water pours into the sea", "Eisiges Wasser strömt ins Meer"], called: ["You bring a cold spell", "Du bringst einen Kälteeinbruch"],
        told: ["Icy water spreads below the surface. Everything in it moves as if in a dream.", "Eisiges Wasser breitet sich unter der Oberfläche aus. Alles darin bewegt sich wie im Traum."],
        head: ["Somebody left the pole open", "Jemand hat den Pol offen gelassen"],
        news: ["Very cold water has arrived without a coat. Cells move slowly, think slowly and complain slowly. The complaints are expected next week.", "Sehr kaltes Wasser ist ohne Jacke angekommen. Zellen bewegen sich langsam, denken langsam und beschweren sich langsam. Die Beschwerden werden nächste Woche erwartet."] },
    Happen { every: 3400.0, lasts: 150.0, whole: false, color: [170, 220, 130],
        name: ["Methane burst", "Methanausbruch"],
        about: ["Click where frozen methane in the seabed shall break up and bubble to the surface", "Klicke, wo gefrorenes Methan im Meeresgrund aufbrechen und nach oben sprudeln soll"],
        good: ["A feast for cells that live from methane, and the gas warms the world", "Ein Fest für Zellen, die von Methan leben, und das Gas wärmt die Welt"],
        bad: ["Burning it uses up the oxygen, and those who breathe it suffocate", "Beim Verbrennen geht der Sauerstoff aus, und wer ihn atmet, erstickt"],
        deed: ["Frozen methane breaks out of the seabed", "Gefrorenes Methan bricht aus dem Meeresgrund"], called: ["You let methane break out of the seabed", "Du lässt Methan aus dem Meeresgrund brechen"],
        told: ["The seabed exhales. Gas that lay frozen for ages rises in curtains of bubbles.", "Der Meeresgrund atmet aus. Gas, das ewig gefroren lag, steigt in Vorhängen aus Blasen auf."],
        head: ["Seabed blames the neighbours", "Meeresgrund gibt den Nachbarn die Schuld"],
        news: ["A large amount of gas has escaped from below. Nobody wants to have been it. Methane eaters call it the best smell in years.", "Von unten ist eine große Menge Gas entwichen. Niemand will es gewesen sein. Methanfresser nennen es den besten Geruch seit Jahren."] },
    Happen { every: 3700.0, lasts: 260.0, whole: false, color: [150, 128, 190],
        name: ["Black tide", "Schwarze Flut"],
        about: ["Click where poisonous sulfide shall well up from the ground. Off Namibia this turns the sea milky", "Klicke, wo giftiges Sulfid vom Grund aufquellen soll. Vor Namibia wird das Meer davon milchig"],
        good: ["Whoever lives from sulfide blooms, far from any vent", "Wer von Sulfid lebt, blüht fern jeder heißen Quelle auf"],
        bad: ["It chokes mitochondria, so whoever breathes oxygen weakens and dies", "Es lähmt die Mitochondrien, also wird schwach und stirbt, wer Sauerstoff atmet"],
        deed: ["Poisoned water wells up from the deep", "Vergiftetes Wasser quillt aus der Tiefe"], called: ["You let poisoned water well up", "Du lässt vergiftetes Wasser aufquellen"],
        told: ["Dark water rises, and it smells of rotten eggs. For a few, that is the smell of dinner.", "Dunkles Wasser steigt auf, und es riecht nach faulen Eiern. Für einige riecht so das Abendessen."],
        head: ["Bad air from the cellar", "Dicke Luft aus dem Keller"],
        news: ["Poisonous water has come up from below. Breathing is not recommended until further notice. Those who eat sulfur have booked every table.", "Giftiges Wasser ist von unten aufgestiegen. Vom Atmen wird bis auf Weiteres abgeraten. Schwefelfresser haben alle Tische reserviert."] },
    Happen { every: 1700.0, lasts: 320.0, whole: false, color: [110, 200, 210],
        name: ["Whirlpool", "Strudel"],
        about: ["Click where the sea shall turn around itself. It wanders slowly and carries everyone along", "Klicke, wo sich das Meer um sich selbst drehen soll. Er wandert langsam und trägt alle mit"],
        good: ["Lifts food from the deep into the light, so its middle turns green", "Hebt Nahrung aus der Tiefe ins Licht, also wird seine Mitte grün"],
        bad: ["Weak swimmers are carried into the cold and the dark, and hunters lose their prey", "Schwache Schwimmer landen in Kälte und Dunkelheit, und Jäger verlieren ihre Beute"],
        deed: ["A great whirlpool begins to turn", "Ein großer Strudel beginnt sich zu drehen"], called: ["You stir up a whirlpool", "Du rührst einen Strudel auf"],
        told: ["The water has begun to turn. Up becomes down for everyone who can't swim against it.", "Das Wasser dreht sich. Oben wird unten für alle, die nicht dagegen anschwimmen können."],
        head: ["Free rides all week", "Eine Woche lang freie Fahrt"],
        news: ["A whirlpool is taking passengers to the deep and back. There is no ticket office and no exit. Most say the view was better at the start.", "Ein Strudel bringt Fahrgäste in die Tiefe und zurück. Es gibt keine Kasse und keinen Ausgang. Die meisten fanden die Aussicht am Anfang besser."] },
    Happen { every: 9000.0, lasts: 110.0, whole: true, color: [226, 226, 250],
        name: ["Comet rain", "Kometenregen"],
        about: ["Pieces of a comet rain down everywhere. Real ones carry amino acids, the building blocks of proteins", "Überall regnen Stücke eines Kometen herab. Echte enthalten Aminosäuren, die Bausteine der Proteine"],
        good: ["Food falls from the sky, even for those who can't make any", "Nahrung fällt vom Himmel, auch für die, die keine machen können"],
        bad: ["Afterwards the crowds that it fed go hungry together", "Danach hungern die Massen gemeinsam, die davon satt geworden sind"],
        deed: ["A comet breaks up and rains into the sea", "Ein Komet zerbricht und regnet ins Meer"], called: ["You let a comet rain into the sea", "Du lässt einen Kometen ins Meer regnen"],
        told: ["Lights fall from the sky, hundreds of them. What melts from them tastes sweet.", "Lichter fallen vom Himmel, Hunderte. Was von ihnen schmilzt, schmeckt süß."],
        head: ["Lunch falls from the sky", "Mittagessen fällt vom Himmel"],
        news: ["Pieces of a comet have been handed out to everybody free of charge. The sender is unknown. Children were born who believe that this is normal.", "Stücke eines Kometen wurden kostenlos an alle verteilt. Der Absender ist unbekannt. Es wurden Kinder geboren, die das für normal halten."] },
    Happen { every: 4300.0, lasts: 200.0, whole: true, color: [255, 214, 110],
        name: ["Solar storm", "Sonnensturm"],
        about: ["The sun throws rays at the world. In 1859 one set fire to telegraph paper", "Die Sonne wirft Strahlen auf die Welt. 1859 setzte einer Telegrafenpapier in Brand"],
        good: ["Children differ much more from their mothers, so evolution leaps", "Kinder unterscheiden sich viel mehr von ihren Müttern, also macht die Evolution Sprünge"],
        bad: ["Harsh light burns whoever stays near the surface without sunscreen or a wall, and breaks DNA", "Hartes Licht verbrennt, wer ohne Sonnenschutz oder Wand nahe der Oberfläche bleibt, und bricht DNA"],
        deed: ["A solar storm hits the world", "Ein Sonnensturm trifft die Welt"], called: ["You call up a solar storm", "Du rufst einen Sonnensturm"],
        told: ["The sky glows at night, and the light burns by day. Many children will be strangers to their mothers.", "Nachts glüht der Himmel, und tags brennt das Licht. Viele Kinder werden ihren Müttern fremd sein."],
        head: ["Sun loses its temper", "Sonne verliert die Beherrschung"],
        news: ["The sun has thrown something at us. Sunscreen is sold out, and the deep reports a housing shortage. Several newborns have too many of something.", "Die Sonne hat etwas nach uns geworfen. Sonnenschutz ist ausverkauft, und in der Tiefe fehlen Wohnungen. Mehrere Neugeborene haben von etwas zu viel."] },
    Happen { every: 2500.0, lasts: 60.0, whole: true, color: [214, 96, 150],
        name: ["Outbreak", "Seuche"],
        about: ["Viruses appear that fit the most common species. In real seas they kill about a fifth of the microbes by weight each day", "Viren tauchen auf, die zur häufigsten Art passen. In echten Meeren töten sie täglich etwa ein Fünftel der Mikroben nach Gewicht"],
        good: ["Rare species get their turn, and burst cells feed the others", "Seltene Arten kommen zum Zug, und geplatzte Zellen ernähren die anderen"],
        bad: ["Whoever has won so far falls ill, most of all in dense crowds", "Wer bisher gewonnen hat, wird krank, am meisten in dichten Mengen"],
        deed: ["An outbreak hits the most common species", "Eine Seuche trifft die häufigste Art"], called: ["You start an outbreak", "Du löst eine Seuche aus"],
        told: ["The most common of them are falling ill. They stood too close together for too long.", "Die Häufigsten von ihnen werden krank. Sie standen zu lange zu dicht beisammen."],
        head: ["Something is going around", "Da geht etwas um"],
        news: ["The most popular species of the sea has caught something. Doctors recommend keeping a distance and being rare.", "Die beliebteste Art des Meeres hat sich etwas eingefangen. Ärzte empfehlen, Abstand zu halten und selten zu sein."] },
    Happen { every: 3100.0, lasts: 420.0, whole: true, color: [212, 172, 108],
        name: ["Dust storm", "Staubsturm"],
        about: ["Wind carries desert dust over the sea. Dust from the Sahara feeds the real Atlantic with iron", "Wind trägt Wüstenstaub über das Meer. Staub aus der Sahara versorgt den echten Atlantik mit Eisen"],
        good: ["Iron and nitrogen fall everywhere, and green deserts bloom", "Überall fallen Eisen und Stickstoff, und leere Meere werden grün"],
        bad: ["A third less light, and the bloom that follows uses up the oxygen below", "Ein Drittel weniger Licht, und die Blüte danach verbraucht unten den Sauerstoff"],
        deed: ["A dust storm blows out to sea", "Ein Staubsturm zieht aufs Meer hinaus"], called: ["You send a dust storm", "Du schickst einen Staubsturm"],
        told: ["The sky turns yellow. What falls from it is a desert, and algae love deserts.", "Der Himmel wird gelb. Was von ihm fällt, ist eine Wüste, und Algen lieben Wüsten."],
        head: ["Desert moves to the sea", "Wüste zieht ans Meer"],
        news: ["A desert has been delivered in small pieces. Windows should stay closed. Algae have eaten the first dunes.", "Eine Wüste wurde in kleinen Stücken geliefert. Fenster bitte geschlossen halten. Algen haben die ersten Dünen gegessen."] },
    Happen { every: 5200.0, lasts: 75.0, whole: false, color: [92, 150, 220],
        name: ["Giant wave", "Riesenwelle"],
        about: ["Click where a giant wave shall start. It runs once around the sea and moves the water down to the ground", "Klicke, wo eine Riesenwelle beginnen soll. Sie läuft einmal um das Meer und bewegt das Wasser bis zum Grund"],
        good: ["Mixes the deep with the top, and carries cells to places they would never reach", "Mischt die Tiefe mit oben und trägt Zellen an Orte, die sie nie erreicht hätten"],
        bad: ["Tears crowds, mats and hunting grounds apart", "Reißt Schwärme, Matten und Jagdgründe auseinander"],
        deed: ["A giant wave runs around the sea", "Eine Riesenwelle läuft um das Meer"], called: ["You start a giant wave", "Du löst eine Riesenwelle aus"],
        told: ["The whole sea lifts and falls. When it is calm again, nobody has the same neighbours.", "Das ganze Meer hebt und senkt sich. Als es wieder ruhig ist, hat niemand mehr dieselben Nachbarn."],
        head: ["Everybody moves house", "Alle ziehen um"],
        news: ["A giant wave has given every resident a new address. The old ones are no longer valid. Lost relatives can be collected at the other end of the sea.", "Eine Riesenwelle hat allen Bewohnern eine neue Adresse gegeben. Die alten gelten nicht mehr. Verlorene Verwandte können am anderen Ende des Meeres abgeholt werden."] },
];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_event_has_its_words_and_numbers() {
        for (i, h) in ALL.iter().enumerate() {
            assert!(h.lasts < h.every && Happen::of(tree::HAPPEN + i as u32).unwrap().0 == i && Happen::of(tree::CALL_HAPPEN + i as u32).unwrap().0 == i);
            for w in [h.name, h.about, h.good, h.bad, h.deed, h.called, h.told, h.head, h.news] {
                assert!(!w[0].is_empty() && !w[1].is_empty() && w[0] != w[1], "{w:?}");
            }
        }
        assert!(Happen::of(tree::HATCH).is_none() && Happen::of(tree::CALL_STORM).is_none());
    }
}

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
    /// Gas from the ground and food, about 1 for much of it. Below 0, carbon dioxide bubbles up instead of methane.
    pub methane: f32,
    /// Below 0, weeds float above and take the light.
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
pub const ICEBERG: usize = 10;
pub const NOVA: usize = 11;
pub const WINTER: usize = 12;
pub const RICH: usize = 13;
pub const HURRICANE: usize = 14;
pub const FLOOD: usize = 15;
pub const OIL: usize = 16;
pub const CALM: usize = 17;
pub const NINO: usize = 18;
pub const FIRE: usize = 19;
pub const SPOUT: usize = 20;
pub const EDDY: usize = 21;
pub const FIELD: usize = 22;
pub const CHOKE: usize = 23;
pub const WEEDS: usize = 24;
pub const INVADER: usize = 25;
pub const DROUGHT: usize = 26;
pub const DRYING: usize = 27;

/// The places of a moment as the shaders want them, in world units: the middle, the reach and the spin, then heat, methane,
/// sulfide and food. Food below 0 is oil.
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
        ALL.iter().enumerate().find(|(i, _)| what == tree::happened(*i) || what == tree::calling(*i))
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
pub const ALL: [Happen; 28] = [
    Happen { every: 3100.0, lasts: 420.0, whole: false, color: [240, 132, 74],
        name: ["Heat wave", "Hitzewelle"],
        about: ["Click where the upper water shall get up to 10 degrees warmer. A real one in the Pacific, called the Blob, lasted for years", "Klicke, wo das obere Wasser bis zu 10 Grad wärmer werden soll. Eine echte im Pazifik, der Blob, dauerte Jahre"],
        good: ["Whoever likes warmth grows faster, and new species come in from the tropics", "Wer Wärme mag, wächst schneller, und neue Arten kommen aus den Tropen"],
        bad: ["Chloroplasts fail first, then whole cells die, and the water holds less oxygen", "Zuerst versagen die Chloroplasten, dann sterben ganze Zellen, und das Wasser hält weniger Sauerstoff"],
        deed: ["A heat wave settles over the sea", "Eine Hitzewelle legt sich über das Meer"], called: ["You bring a heat wave", "Du bringst eine Hitzewelle"],
        told: ["The upper water is heating up. Algae go pale first. Whoever can should leave.", "Das obere Wasser heizt sich auf. Zuerst werden die Algen blass. Wer kann, sollte gehen."],
        head: ["Bath water, now for everyone", "Badewasser, jetzt für alle"],
        news: ["Part of the sea has become ten degrees warmer. Holidaymakers are pleased, residents less so. Plants are advised to stay in the shade, which they are.", "Ein Teil des Meeres ist zehn Grad wärmer geworden. Urlauber freuen sich, Anwohner weniger. Pflanzen wird geraten, im Schatten zu bleiben, den sie selbst werfen."] },
    Happen { every: 3800.0, lasts: 420.0, whole: false, color: [130, 190, 240],
        name: ["Cold spell", "Kältewelle"],
        about: ["Click where the upper water shall get up to 12 degrees colder", "Klicke, wo das obere Wasser bis zu 12 Grad kälter werden soll"],
        good: ["Cold water sinks and stirs up food, and it holds more oxygen", "Kaltes Wasser sinkt und wirbelt Nahrung auf, und es hält mehr Sauerstoff"],
        bad: ["Everything slows down, and tropical cells freeze", "Alles wird langsamer, und tropische Zellen erfrieren"],
        deed: ["Icy water pours into the sea", "Eisiges Wasser strömt ins Meer"], called: ["You bring a cold spell", "Du bringst einen Kälteeinbruch"],
        told: ["Icy water spreads below the surface. Everything in it moves as if in a dream.", "Eisiges Wasser breitet sich unter der Oberfläche aus. Alles darin bewegt sich wie im Traum."],
        head: ["Somebody left the pole open", "Jemand hat den Pol offen gelassen"],
        news: ["Very cold water has arrived without a coat. Cells move slowly, think slowly and complain slowly. The complaints are expected next week.", "Sehr kaltes Wasser ist ohne Jacke angekommen. Zellen bewegen sich langsam, denken langsam und beschweren sich langsam. Die Beschwerden werden nächste Woche erwartet."] },
    Happen { every: 4800.0, lasts: 150.0, whole: false, color: [170, 220, 130],
        name: ["Methane burst", "Gasausbruch"],
        about: ["Click where frozen methane in the seabed shall break up and bubble to the surface", "Klicke, wo gefrorenes Methan im Meeresgrund aufbrechen und nach oben sprudeln soll"],
        good: ["A feast for cells that live from methane, and the gas warms the world", "Ein Fest für Zellen, die von Methan leben, und das Gas wärmt die Welt"],
        bad: ["Burning it uses up the oxygen, and those who breathe it suffocate", "Beim Verbrennen geht der Sauerstoff aus, und wer ihn atmet, erstickt"],
        deed: ["Frozen methane breaks out of the seabed", "Gefrorenes Methan bricht aus dem Meeresgrund"], called: ["You let methane break out of the seabed", "Du lässt Methan aus dem Meeresgrund brechen"],
        told: ["The seabed exhales. Gas that lay frozen for ages rises in curtains of bubbles.", "Der Meeresgrund atmet aus. Gas, das ewig gefroren lag, steigt in Vorhängen aus Blasen auf."],
        head: ["Seabed blames the neighbours", "Meeresgrund gibt den Nachbarn die Schuld"],
        news: ["A large amount of gas has escaped from below. Nobody wants to have been it. Methane eaters call it the best smell in years.", "Von unten ist eine große Menge Gas entwichen. Niemand will es gewesen sein. Methanfresser nennen es den besten Geruch seit Jahren."] },
    Happen { every: 5200.0, lasts: 260.0, whole: false, color: [150, 128, 190],
        name: ["Black tide", "Schwarze Flut"],
        about: ["Click where poisonous sulfide shall well up from the ground. Off Namibia this turns the sea milky", "Klicke, wo giftiges Sulfid vom Grund aufquellen soll. Vor Namibia wird das Meer davon milchig"],
        good: ["Whoever lives from sulfide blooms, far from any vent", "Wer von Sulfid lebt, blüht fern jeder heißen Quelle auf"],
        bad: ["It chokes mitochondria, so whoever breathes oxygen weakens and dies", "Es lähmt die Mitochondrien, also wird schwach und stirbt, wer Sauerstoff atmet"],
        deed: ["Poisoned water wells up from the deep", "Vergiftetes Wasser quillt aus der Tiefe"], called: ["You let poisoned water well up", "Du lässt vergiftetes Wasser aufquellen"],
        told: ["Dark water rises, and it smells of rotten eggs. For a few, that is the smell of dinner.", "Dunkles Wasser steigt auf, und es riecht nach faulen Eiern. Für einige riecht so das Abendessen."],
        head: ["Bad air from the cellar", "Dicke Luft aus dem Keller"],
        news: ["Poisonous water has come up from below. Breathing is not recommended until further notice. Those who eat sulfur have booked every table.", "Giftiges Wasser ist von unten aufgestiegen. Vom Atmen wird bis auf Weiteres abgeraten. Schwefelfresser haben alle Tische reserviert."] },
    Happen { every: 2400.0, lasts: 320.0, whole: false, color: [110, 200, 210],
        name: ["Whirlpool", "Strudel"],
        about: ["Click where the sea shall turn around itself. It wanders slowly and carries everyone along", "Klicke, wo sich das Meer um sich selbst drehen soll. Er wandert langsam und trägt alle mit"],
        good: ["Lifts food from the deep into the light, so its middle turns green", "Hebt Nahrung aus der Tiefe ins Licht, also wird seine Mitte grün"],
        bad: ["Weak swimmers are carried into the cold and the dark, and hunters lose their prey", "Schwache Schwimmer landen in Kälte und Dunkelheit, und Jäger verlieren ihre Beute"],
        deed: ["A great whirlpool begins to turn", "Ein großer Strudel beginnt sich zu drehen"], called: ["You stir up a whirlpool", "Du rührst einen Strudel auf"],
        told: ["The water has begun to turn. Up becomes down for everyone who can't swim against it.", "Das Wasser dreht sich. Oben wird unten für alle, die nicht dagegen anschwimmen können."],
        head: ["Free rides all week", "Eine Woche lang freie Fahrt"],
        news: ["A whirlpool is taking passengers to the deep and back. There is no ticket office and no exit. Most say the view was better at the start.", "Ein Strudel bringt Fahrgäste in die Tiefe und zurück. Es gibt keine Kasse und keinen Ausgang. Die meisten fanden die Aussicht am Anfang besser."] },
    Happen { every: 12600.0, lasts: 110.0, whole: true, color: [226, 226, 250],
        name: ["Comet rain", "Kometenregen"],
        about: ["Pieces of a comet rain down everywhere. Real ones carry amino acids, the building blocks of proteins", "Überall regnen Stücke eines Kometen herab. Echte enthalten Aminosäuren, die Bausteine der Proteine"],
        good: ["Food falls from the sky, even for those who can't make any", "Nahrung fällt vom Himmel, auch für die, die keine machen können"],
        bad: ["Afterwards the crowds that it fed go hungry together", "Danach hungern die Massen gemeinsam, die davon satt geworden sind"],
        deed: ["A comet breaks up and rains into the sea", "Ein Komet zerbricht und regnet ins Meer"], called: ["You let a comet rain into the sea", "Du lässt einen Kometen ins Meer regnen"],
        told: ["Lights fall from the sky, hundreds of them. What melts from them tastes sweet.", "Lichter fallen vom Himmel, Hunderte. Was von ihnen schmilzt, schmeckt süß."],
        head: ["Lunch falls from the sky", "Mittagessen fällt vom Himmel"],
        news: ["Pieces of a comet have been handed out to everybody free of charge. The sender is unknown. Children were born who believe that this is normal.", "Stücke eines Kometen wurden kostenlos an alle verteilt. Der Absender ist unbekannt. Es wurden Kinder geboren, die das für normal halten."] },
    Happen { every: 6000.0, lasts: 200.0, whole: true, color: [255, 214, 110],
        name: ["Solar storm", "Sonnensturm"],
        about: ["The sun throws rays at the world. In 1859 one set fire to telegraph paper", "Die Sonne wirft Strahlen auf die Welt. 1859 setzte einer Telegrafenpapier in Brand"],
        good: ["Children differ much more from their mothers, so evolution leaps", "Kinder unterscheiden sich viel mehr von ihren Müttern, also macht die Evolution Sprünge"],
        bad: ["Harsh light burns whoever stays near the surface without sunscreen or a wall, and breaks DNA", "Hartes Licht verbrennt, wer ohne Sonnenschutz oder Wand nahe der Oberfläche bleibt, und bricht DNA"],
        deed: ["A solar storm hits the world", "Ein Sonnensturm trifft die Welt"], called: ["You call up a solar storm", "Du rufst einen Sonnensturm"],
        told: ["The sky glows at night, and the light burns by day. Many children will be strangers to their mothers.", "Nachts glüht der Himmel, und tags brennt das Licht. Viele Kinder werden ihren Müttern fremd sein."],
        head: ["Sun loses its temper", "Sonne verliert die Beherrschung"],
        news: ["The sun has thrown something at us. Sunscreen is sold out, and the deep reports a housing shortage. Several newborns have too many of something.", "Die Sonne hat etwas nach uns geworfen. Sonnenschutz ist ausverkauft, und in der Tiefe fehlen Wohnungen. Mehrere Neugeborene haben von etwas zu viel."] },
    Happen { every: 3500.0, lasts: 60.0, whole: true, color: [214, 96, 150],
        name: ["Outbreak", "Seuche"],
        about: ["Viruses appear that fit the most common species. In real seas they kill about a fifth of the microbes by weight each day", "Viren tauchen auf, die zur häufigsten Art passen. In echten Meeren töten sie täglich etwa ein Fünftel der Mikroben nach Gewicht"],
        good: ["Rare species get their turn, and burst cells feed the others", "Seltene Arten kommen zum Zug, und geplatzte Zellen ernähren die anderen"],
        bad: ["Whoever has won so far falls ill, most of all in dense crowds", "Wer bisher gewonnen hat, wird krank, am meisten in dichten Mengen"],
        deed: ["An outbreak hits the most common species", "Eine Seuche trifft die häufigste Art"], called: ["You start an outbreak", "Du löst eine Seuche aus"],
        told: ["The most common of them are falling ill. They stood too close together for too long.", "Die Häufigsten von ihnen werden krank. Sie standen zu lange zu dicht beisammen."],
        head: ["Something is going around", "Da geht etwas um"],
        news: ["The most popular species of the sea has caught something. Doctors recommend keeping a distance and being rare.", "Die beliebteste Art des Meeres hat sich etwas eingefangen. Ärzte empfehlen, Abstand zu halten und selten zu sein."] },
    Happen { every: 4300.0, lasts: 420.0, whole: true, color: [212, 172, 108],
        name: ["Dust storm", "Staubsturm"],
        about: ["Wind carries desert dust over the sea. Dust from the Sahara feeds the real Atlantic with iron", "Wind trägt Wüstenstaub über das Meer. Staub aus der Sahara versorgt den echten Atlantik mit Eisen"],
        good: ["Iron and nitrogen fall everywhere, and green deserts bloom", "Überall fallen Eisen und Stickstoff, und leere Meere werden grün"],
        bad: ["A third less light, and the bloom that follows uses up the oxygen below", "Ein Drittel weniger Licht, und die Blüte danach verbraucht unten den Sauerstoff"],
        deed: ["A dust storm blows out to sea", "Ein Staubsturm zieht aufs Meer hinaus"], called: ["You send a dust storm", "Du schickst einen Staubsturm"],
        told: ["The sky turns yellow. What falls from it is a desert, and algae love deserts.", "Der Himmel wird gelb. Was von ihm fällt, ist eine Wüste, und Algen lieben Wüsten."],
        head: ["Desert moves to the sea", "Wüste zieht ans Meer"],
        news: ["A desert has been delivered in small pieces. Windows should stay closed. Algae have eaten the first dunes.", "Eine Wüste wurde in kleinen Stücken geliefert. Fenster bitte geschlossen halten. Algen haben die ersten Dünen gegessen."] },
    Happen { every: 7300.0, lasts: 75.0, whole: false, color: [92, 150, 220],
        name: ["Giant wave", "Riesenwelle"],
        about: ["Click where a giant wave shall start. It runs once around the sea and moves the water down to the ground", "Klicke, wo eine Riesenwelle beginnen soll. Sie läuft einmal um das Meer und bewegt das Wasser bis zum Grund"],
        good: ["Mixes the deep with the top, and carries cells to places they would never reach", "Mischt die Tiefe mit oben und trägt Zellen an Orte, die sie nie erreicht hätten"],
        bad: ["Tears crowds, mats and hunting grounds apart", "Reißt Schwärme, Matten und Jagdgründe auseinander"],
        deed: ["A giant wave runs around the sea", "Eine Riesenwelle läuft um das Meer"], called: ["You start a giant wave", "Du löst eine Riesenwelle aus"],
        told: ["The whole sea lifts and falls. When it is calm again, nobody has the same neighbours.", "Das ganze Meer hebt und senkt sich. Als es wieder ruhig ist, hat niemand mehr dieselben Nachbarn."],
        head: ["Everybody moves house", "Alle ziehen um"],
        news: ["A giant wave has given every resident a new address. The old ones are no longer valid. Lost relatives can be collected at the other end of the sea.", "Eine Riesenwelle hat allen Bewohnern eine neue Adresse gegeben. Die alten gelten nicht mehr. Verlorene Verwandte können am anderen Ende des Meeres abgeholt werden."] },
    Happen { every: 4100.0, lasts: 480.0, whole: false, color: [196, 226, 244],
        name: ["Iceberg", "Eisberg"],
        about: ["Click where a mountain of ice shall drift in. Real ones melt slowly and leave a green trail, because they carry iron", "Klicke, wo ein Berg aus Eis hereintreiben soll. Echte schmelzen langsam und hinterlassen eine grüne Spur, weil sie Eisen mitbringen"],
        good: ["The meltwater feeds algae all along its way", "Das Schmelzwasser ernährt Algen auf seinem ganzen Weg"],
        bad: ["The water around it is up to 8 degrees colder, too cold for most", "Das Wasser um ihn ist bis zu 8 Grad kälter, zu kalt für die meisten"],
        deed: ["An iceberg drifts into the sea", "Ein Eisberg treibt ins Meer"], called: ["You send an iceberg", "Du schickst einen Eisberg"],
        told: ["Something white and very large is coming. It is cold beside it, and green behind it.", "Etwas Weißes, sehr Großes kommt. Neben ihm ist es kalt, und hinter ihm wird es grün."],
        head: ["Large guest brings own ice", "Großer Gast bringt eigenes Eis mit"],
        news: ["An iceberg has arrived and refuses to say how long it will stay. Nine tenths of it could not be reached for comment. Algae follow it like a band.", "Ein Eisberg ist da und will nicht sagen, wie lange er bleibt. Neun Zehntel von ihm waren nicht zu sprechen. Algen folgen ihm wie einer Band."] },
    Happen { every: 22400.0, lasts: 600.0, whole: true, color: [206, 170, 255],
        name: ["Exploding star", "Supernova"],
        about: ["A nearby star explodes and thins the ozone. Iron from such stars, millions of years old, lies in the seabed of the real Pacific", "Ein naher Stern explodiert und macht das Ozon dünn. Eisen von solchen Sternen, Millionen Jahre alt, liegt im Grund des echten Pazifiks"],
        good: ["The deep and all who wear sunscreen take over the world, and children change more", "Die Tiefe und alle mit Sonnenschutz übernehmen die Welt, und Kinder verändern sich stärker"],
        bad: ["Harsh light burns the surface for days, not only for hours", "Hartes Licht verbrennt die Oberfläche tagelang, nicht nur für Stunden"],
        deed: ["A star explodes nearby, and the ozone grows thin", "Ein Stern explodiert in der Nähe, und das Ozon wird dünn"], called: ["You blow up a star nearby", "Du sprengst einen Stern in der Nähe"],
        told: ["There is a second light in the sky. It is beautiful. Stay below.", "Am Himmel steht ein zweites Licht. Es ist schön. Bleibt unten."],
        head: ["Star quits with a bang", "Stern kündigt mit einem Knall"],
        news: ["A star has ended its career and wants everyone to know. Flats in the deep are gone within minutes. At the surface you can now read at night, if you survive the day.", "Ein Stern hat seine Laufbahn beendet und will, dass alle es wissen. Wohnungen in der Tiefe sind nach Minuten weg. An der Oberfläche kann man jetzt nachts lesen, wenn man den Tag übersteht."] },
    Happen { every: 19600.0, lasts: 520.0, whole: true, color: [170, 120, 104],
        name: ["Volcanic winter", "Vulkanwinter"],
        about: ["A supervolcano far away darkens the sky. After Tambora, 1816 became a year without a summer", "Ein ferner Supervulkan verdunkelt den Himmel. Nach dem Tambora wurde 1816 ein Jahr ohne Sommer"],
        good: ["Its ash carries iron, and when the sky clears the sea turns green", "Seine Asche bringt Eisen, und wenn der Himmel aufklart, wird das Meer grün"],
        bad: ["Little light for days and a colder sea, so plants starve first and grazers after them", "Tagelang wenig Licht und ein kälteres Meer, also verhungern erst Pflanzen und nach ihnen Weidegänger"],
        deed: ["Ash of a supervolcano darkens the sky", "Die Asche eines Supervulkans verdunkelt den Himmel"], called: ["You bring a volcanic winter", "Du bringst einen vulkanischen Winter"],
        told: ["The summer has been called off. Those with stores of sugar will see the next one.", "Der Sommer fällt aus. Wer Zucker gespart hat, erlebt den nächsten."],
        head: ["Summer cancelled", "Sommer abgesagt"],
        news: ["Owing to ash, this summer will not take place. Tickets stay valid for the next one. Plants have asked whether anybody can turn the light back on.", "Wegen Asche findet dieser Sommer nicht statt. Karten gelten für den nächsten. Pflanzen fragen, ob jemand das Licht wieder anmachen kann."] },
    Happen { every: 2800.0, lasts: 420.0, whole: false, color: [92, 196, 128],
        name: ["Rich upwelling", "Auftrieb"],
        about: ["Click where wind shall draw up cold, rich water. Such coasts are about one percent of the real sea and give a fifth of all fish", "Klicke, wo Wind kaltes, reiches Wasser heraufziehen soll. Solche Küsten sind etwa ein Prozent des echten Meeres und geben ein Fünftel aller Fische"],
        good: ["The best pasture of the sea, first for algae, then for all who eat them", "Die beste Weide des Meeres, erst für Algen, dann für alle, die sie fressen"],
        bad: ["It is cold there, and what sinks from the bloom uses up the oxygen below", "Es ist dort kalt, und was aus der Blüte absinkt, verbraucht unten den Sauerstoff"],
        deed: ["Rich water wells up from the deep", "Reiches Wasser quillt aus der Tiefe"], called: ["You draw up rich water", "Du ziehst reiches Wasser herauf"],
        told: ["Down there lay the leftovers of a thousand years. Now they are being served.", "Dort unten lagen die Reste von tausend Jahren. Jetzt werden sie serviert."],
        head: ["Buffet opens near the coast", "Büfett an der Küste eröffnet"],
        news: ["Cold water full of food has come up. The queue starts at the surface. Guests are asked not to eat the other guests, which nobody has ever obeyed.", "Kaltes Wasser voller Nahrung ist aufgestiegen. Die Schlange beginnt an der Oberfläche. Gäste werden gebeten, andere Gäste nicht zu essen, woran sich noch nie jemand gehalten hat."] },
    Happen { every: 3600.0, lasts: 150.0, whole: false, color: [142, 168, 190],
        name: ["Hurricane", "Hurrikan"],
        about: ["Click where a hurricane shall start. Real ones need water of about 26 degrees and leave a cold, green trail", "Klicke, wo ein Hurrikan beginnen soll. Echte brauchen Wasser von etwa 26 Grad und hinterlassen eine kalte, grüne Spur"],
        good: ["It pulls food and oxygen through the water, and carries spores through the air", "Er zieht Nahrung und Sauerstoff durchs Wasser und trägt Sporen durch die Luft"],
        bad: ["Whoever lives at the surface is thrown about, dried out or dragged into the dark", "Wer an der Oberfläche lebt, wird herumgeworfen, ausgetrocknet oder ins Dunkle gezogen"],
        deed: ["A hurricane crosses the sea", "Ein Hurrikan zieht über das Meer"], called: ["You send a hurricane", "Du schickst einen Hurrikan"],
        told: ["The sky has begun to turn. In its middle it is quiet, and nobody is there to enjoy it.", "Der Himmel hat begonnen, sich zu drehen. In seiner Mitte ist es still, und niemand ist da, um es zu genießen."],
        head: ["Wind has strong opinions", "Wind hat eine starke Meinung"],
        news: ["A hurricane has redecorated the surface. Several residents were last seen in the air. The food it stirred up has been praised by everyone who is still there.", "Ein Hurrikan hat die Oberfläche neu eingerichtet. Mehrere Bewohner wurden zuletzt in der Luft gesehen. Die aufgewirbelte Nahrung wird von allen gelobt, die noch da sind."] },
    Happen { every: 3400.0, lasts: 260.0, whole: true, color: [168, 134, 88],
        name: ["Great flood", "Große Flut"],
        about: ["It rains for days, and the river brings mud and food. Fresh water lies on top of the salty sea like a lid", "Es regnet tagelang, und der Fluss bringt Schlamm und Nahrung. Süßwasser liegt wie ein Deckel auf dem salzigen Meer"],
        good: ["Nitrogen, phosphate and iron for everyone near the river", "Stickstoff, Phosphat und Eisen für alle nahe am Fluss"],
        bad: ["Cells made for salt swell in the fresh water, and those without a pump may burst", "Zellen, die Salz gewohnt sind, quellen im Süßwasser auf, und wer keine Pumpe hat, kann platzen"],
        deed: ["A great flood pours into the sea", "Eine große Flut ergießt sich ins Meer"], called: ["You let it rain for days", "Du lässt es tagelang regnen"],
        told: ["The land is moving into the sea, one brown river at a time.", "Das Land zieht ins Meer um, mit einem braunen Fluss nach dem anderen."],
        head: ["Rain forgets to stop", "Regen vergisst aufzuhören"],
        news: ["It has been raining since anyone can remember, which is about four minutes. The river delivers soil without being asked. Balloons and cells swell alike.", "Es regnet, seit man denken kann, also seit etwa vier Minuten. Der Fluss liefert ungefragt Erde. Ballons und Zellen quellen gleichermaßen auf."] },
    Happen { every: 7300.0, lasts: 400.0, whole: false, color: [150, 120, 84],
        name: ["Oil seep", "Ölquelle"],
        about: ["Click where oil shall rise from the seabed. About half of the oil that gets into real seas comes from such cracks by itself", "Klicke, wo Öl aus dem Meeresgrund steigen soll. Etwa die Hälfte des Öls in echten Meeren kommt von selbst aus solchen Rissen"],
        good: ["Microbes that live from scraps feast on it. After the great spill of 2010 they ate much of the oil in the Gulf of Mexico", "Mikroben, die von Resten leben, schlemmen. Nach der großen Ölpest von 2010 fraßen sie viel vom Öl im Golf von Mexiko"],
        bad: ["Eating it uses up the oxygen, and it brings no nitrogen, so little can be built from it", "Beim Fressen geht der Sauerstoff aus, und Stickstoff bringt es keinen mit, also lässt sich wenig daraus bauen"],
        deed: ["Oil seeps out of the seabed", "Öl quillt aus dem Meeresgrund"], called: ["You open an oil seep", "Du öffnest eine Ölquelle"],
        told: ["Dark drops rise from a crack. They were algae once, a hundred million years ago. Now they are food again.", "Dunkle Tropfen steigen aus einem Riss. Vor hundert Millionen Jahren waren sie Algen. Jetzt sind sie wieder Nahrung."],
        head: ["Seabed strikes it rich", "Meeresgrund wird über Nacht reich"],
        news: ["Oil has been found. Several countries wanted to call at once, but there are none. Bacteria have started eating the economy.", "Es wurde Öl gefunden. Mehrere Länder wollten sofort anrufen, aber es gibt keine. Bakterien haben begonnen, die Wirtschaft aufzufressen."] },
    Happen { every: 5700.0, lasts: 420.0, whole: true, color: [170, 196, 204],
        name: ["Dead calm", "Flaute"],
        about: ["The wind goes to sleep over the whole sea. Sailors once feared the calms near the equator, where ships lay still for weeks", "Der Wind schläft über dem ganzen Meer ein. Seeleute fürchteten einst die Kalmen am Äquator, wo Schiffe wochenlang stilllagen"],
        good: ["Clear light, no storms, and blue-green algae that make their own nitrogen food take over", "Klares Licht, keine Stürme, und Blaualgen, die ihre Stickstoffnahrung selbst machen, übernehmen"],
        bad: ["Nothing stirs food up from the deep, and too little oxygen gets down", "Nichts wirbelt Nahrung aus der Tiefe auf, und zu wenig Sauerstoff gelangt hinab"],
        deed: ["The wind goes to sleep", "Der Wind schläft ein"], called: ["You put the wind to sleep", "Du lässt den Wind einschlafen"],
        told: ["Not a ripple. The surface lies like glass, and below it the food slowly runs out.", "Keine Welle. Die Oberfläche liegt da wie Glas, und darunter geht langsam die Nahrung aus."],
        head: ["Nothing happens", "Es passiert nichts"],
        news: ["Our reporter waited all day. The wind did not come. Experts call this a serious event, but could not say why without yawning.", "Unser Reporter hat den ganzen Tag gewartet. Der Wind kam nicht. Fachleute sprechen von einem ernsten Ereignis, konnten es aber nicht ohne Gähnen erklären."] },
    Happen { every: 6900.0, lasts: 600.0, whole: false, color: [236, 164, 96],
        name: ["El Niño", "El-Niño-Jahr"],
        about: ["Click where warm water shall spread over almost half of the sea and lie on the cold, rich water like a lid. It comes to the real Pacific every two to seven years", "Klicke, wo sich warmes Wasser über fast das halbe Meer legen soll, wie ein Deckel auf dem kalten, reichen Wasser. In den echten Pazifik kommt es alle zwei bis sieben Jahre"],
        good: ["A long summer for everyone who likes it warm. Species from the tropics move in", "Ein langer Sommer für alle, die es warm mögen. Arten aus den Tropen ziehen ein"],
        bad: ["Weak wind brings up little food, so the best places are suddenly empty", "Schwacher Wind holt wenig Nahrung herauf, also sind die besten Plätze plötzlich leer"],
        deed: ["El Niño begins", "Ein El-Niño-Jahr beginnt"], called: ["You bring El Niño", "Du bringst ein El-Niño-Jahr"],
        told: ["The wind lets go, and warm water rolls back over the sea. Where there was plenty, there is now only a nice view.", "Der Wind lässt nach, und warmes Wasser rollt über das Meer zurück. Wo es alles gab, gibt es jetzt nur noch eine schöne Aussicht."],
        head: ["Best restaurant in town closed", "Bestes Lokal am Platz geschlossen"],
        news: ["Warm water has settled on top of the buffet and does not plan to move for a while. Fishermen in Peru gave it its name around Christmas. Nobody here has met one.", "Warmes Wasser hat sich auf das Büfett gelegt und will vorerst nicht weg. Fischer in Peru gaben ihm um Weihnachten seinen Namen. Hier hat noch niemand einen getroffen."] },
    Happen { every: 5200.0, lasts: 300.0, whole: true, color: [206, 96, 52],
        name: ["Wildfires", "Waldbrände"],
        about: ["The land burns, and its smoke drifts over the sea. In 2020 smoke from Australia fed a bloom in the ocean thousands of kilometers away", "Das Land brennt, und sein Rauch zieht über das Meer. 2020 ließ Rauch aus Australien Tausende Kilometer entfernt das Leben im Ozean aufblühen"],
        good: ["Ash brings iron and nitrogen, which most of the open sea lacks", "Asche bringt Eisen und Stickstoff, die dem offenen Meer meist fehlen"],
        bad: ["The smoke dims the sun for days", "Der Rauch verdunkelt tagelang die Sonne"],
        deed: ["Smoke from burning land drifts over the sea", "Rauch von brennendem Land zieht über das Meer"], called: ["You set the land on fire", "Du setzt das Land in Brand"],
        told: ["Somewhere beyond the horizon a forest is burning. Down here its ashes are lunch.", "Irgendwo hinter dem Horizont brennt ein Wald. Hier unten ist seine Asche das Mittagessen."],
        head: ["Forest delivered by air", "Wald per Luftpost geliefert"],
        news: ["The sunsets are beautiful and nobody wants to talk about why. Algae have thanked the trees in a short statement and asked for more.", "Die Sonnenuntergänge sind wunderschön, und niemand will darüber reden, warum. Die Algen dankten den Bäumen in einer kurzen Erklärung und baten um mehr."] },
    Happen { every: 2900.0, lasts: 70.0, whole: false, color: [164, 190, 206],
        name: ["Waterspout", "Wasserhose"],
        about: ["Click where a tornado shall dance over the water. Real ones have lifted fish and frogs, which then rained down on land", "Klicke, wo ein Tornado über das Wasser tanzen soll. Echte haben schon Fische und Frösche mitgerissen, die dann über Land herabregneten"],
        good: ["It carries cells across the whole sea, where they can start anew", "Sie trägt Zellen über das ganze Meer, wo sie neu anfangen können"],
        bad: ["The flight dries out whoever has no wall and no shell", "Der Flug trocknet alle aus, die weder Wand noch Schale haben"],
        deed: ["A waterspout dances over the sea", "Eine Wasserhose tanzt über das Meer"], called: ["You send a waterspout", "Du schickst eine Wasserhose"],
        told: ["A thin finger of wind reaches down and picks up a few hundred passengers. Nobody asked where they wanted to go.", "Ein dünner Finger aus Wind greift herab und nimmt ein paar Hundert Fahrgäste mit. Niemand hat gefragt, wohin sie wollten."],
        head: ["New airline, no landing planned", "Neue Fluglinie, Landung nicht geplant"],
        news: ["Travellers describe the start as sudden and the view as excellent. Luggage and water content may arrive separately.", "Reisende beschreiben den Start als plötzlich und die Aussicht als hervorragend. Gepäck und Zellwasser können getrennt ankommen."] },
    Happen { every: 4700.0, lasts: 900.0, whole: false, color: [90, 190, 170],
        name: ["Drifting eddy", "Kaltwirbel"],
        about: ["Click where a wide, slow ring of cold water shall set out. Real eddies wander through the oceans for months, like islands with a climate of their own", "Klicke, wo ein weiter, langsamer Ring aus kaltem Wasser losziehen soll. Echte Wirbel wandern monatelang durch die Ozeane, wie Inseln mit eigenem Klima"],
        good: ["Its middle lifts food out of the deep, and life travels along with it", "Seine Mitte hebt Nahrung aus der Tiefe, und das Leben reist mit"],
        bad: ["Whoever is caught in it leaves home for good, and ends up in other water", "Wer hineingerät, verlässt sein Zuhause für immer und landet in anderem Wasser"],
        deed: ["An eddy sets out across the sea", "Ein Wirbel zieht los über das Meer"], called: ["You set an eddy adrift", "Du schickst einen Wirbel auf die Reise"],
        told: ["A piece of the sea has decided to go its own way, and takes everyone in it along.", "Ein Stück Meer hat beschlossen, seinen eigenen Weg zu gehen, und nimmt alle mit, die darin sind."],
        head: ["Neighbourhood moves away", "Ganzes Viertel zieht um"],
        news: ["An entire district has left with all its residents. The rent is said to be low and the food good. The address changes daily.", "Ein ganzer Bezirk ist samt Bewohnern abgereist. Die Miete soll niedrig und das Essen gut sein. Die Adresse ändert sich täglich."] },
    Happen { every: 5600.0, lasts: 700.0, whole: false, color: [226, 140, 90],
        name: ["New vent field", "Quellfeld"],
        about: ["Click where the seabed shall crack open and hot water full of sulfide pour out. Real vent fields die after some decades, and new ones open elsewhere", "Klicke, wo der Meeresgrund aufreißen und heißes Wasser voller Sulfid austreten soll. Echte Quellfelder sterben nach einigen Jahrzehnten, und anderswo öffnen sich neue"],
        good: ["A city without sunlight can grow here, from microbes to their hunters", "Hier kann eine Stadt ohne Sonnenlicht wachsen, von Mikroben bis zu ihren Jägern"],
        bad: ["It is hot, and sulfide chokes whoever breathes oxygen. When it goes out, everyone has to leave", "Es ist heiß, und Sulfid erstickt alle, die Sauerstoff atmen. Wenn es versiegt, müssen alle fort"],
        deed: ["A new vent field opens in the deep", "In der Tiefe öffnet sich ein neues Quellfeld"], called: ["You open a vent field", "Du öffnest ein Quellfeld"],
        told: ["The ground opens, and the dark gets its own sun, one that smells of eggs.", "Der Boden öffnet sich, und das Dunkel bekommt eine eigene Sonne, eine, die nach Eiern riecht."],
        head: ["Building land with heating", "Bauland mit Heizung"],
        news: ["Plots at the new vent field went within minutes. Free heating, free sulfide, no windows. The contract ends without notice.", "Die Grundstücke am neuen Quellfeld waren in Minuten vergeben. Heizung und Sulfid gratis, keine Fenster. Der Vertrag endet ohne Vorwarnung."] },
    Happen { every: 7600.0, lasts: 150.0, whole: false, color: [176, 190, 196],
        name: ["Choking water", "Gaswolke"],
        about: ["Click where the deep water shall turn over and let its gas out, like a shaken bottle. In 1986 Lake Nyos did this, and a cloud of carbon dioxide killed 1,700 people", "Klicke, wo das tiefe Wasser umkippen und sein Gas ausstoßen soll, wie eine geschüttelte Flasche. 1986 tat das der Nyos-See, und eine Wolke aus Kohlendioxid tötete 1.700 Menschen"],
        good: ["Algae get carbon dioxide in plenty, and whoever lives without oxygen has the place to itself", "Algen bekommen reichlich Kohlendioxid, und wer ohne Sauerstoff lebt, hat den Ort für sich"],
        bad: ["The rising bubbles carry the oxygen off, so grazers and hunters suffocate", "Die aufsteigenden Blasen reißen den Sauerstoff mit, also ersticken Weidegänger und Jäger"],
        deed: ["The water turns over and chokes a part of the sea", "Das Wasser kippt um und erstickt einen Teil des Meeres"], called: ["You make the water choke", "Du lässt das Wasser ersticken"],
        told: ["For ages the deep held its breath. Now it lets go, all at once.", "Eine Ewigkeit hielt die Tiefe den Atem an. Jetzt lässt sie los, alles auf einmal."],
        head: ["Sea opens like lemonade", "Meer geht auf wie Limonade"],
        news: ["Pretty bubbles, bad air. Residents who need oxygen are asked to be elsewhere. Those who don't are asking about the empty flats.", "Schöne Blasen, schlechte Luft. Wer Sauerstoff braucht, möge woanders sein. Wer keinen braucht, fragt schon nach den leeren Wohnungen."] },
    Happen { every: 4400.0, lasts: 800.0, whole: false, color: [196, 160, 60],
        name: ["Floating weeds", "Algenwiese"],
        about: ["Click where a meadow of brown weeds shall float in. The real one, Sargassum, reaches from Africa to Mexico in some years", "Klicke, wo eine Wiese aus braunen Algen antreiben soll. Die echte aus Sargassum reicht in manchen Jahren von Afrika bis Mexiko"],
        good: ["Shade and shelter from harsh rays, and food for whoever hides below", "Schatten und Schutz vor harten Strahlen, und Nahrung für alle, die sich darunter verstecken"],
        bad: ["It takes the light from the algae below", "Sie nimmt den Algen darunter das Licht"],
        deed: ["A meadow of weeds drifts in", "Eine Algenwiese treibt herein"], called: ["You let weeds drift in", "Du lässt Algen antreiben"],
        told: ["A golden roof slides over the sea. Below it, dusk falls at noon.", "Ein goldenes Dach schiebt sich über das Meer. Darunter wird es mittags dämmrig."],
        head: ["Free roof for a whole district", "Gratis-Dach für einen ganzen Bezirk"],
        news: ["Hunters praise the cosy light. Algae have complained about the new neighbour upstairs, who doesn't answer the door.", "Jäger loben das gemütliche Licht. Algen beschweren sich über den neuen Nachbarn oben, der die Tür nicht öffnet."] },
    Happen { every: 6400.0, lasts: 60.0, whole: false, color: [236, 96, 150],
        name: ["Invaders", "Eindringlinge"],
        about: ["Click where strangers from another sea shall arrive. In real life a comb jelly in the ballast water of ships emptied the Black Sea of plankton within ten years", "Klicke, wo Fremde aus einem anderen Meer ankommen sollen. In echt hat eine Rippenqualle aus dem Ballastwasser von Schiffen das Schwarze Meer in zehn Jahren fast leer gefressen"],
        good: ["New genes and new ways to live", "Neue Gene und neue Arten zu leben"],
        bad: ["They are large, tough and venomous, and the viruses here don't fit them, so they can push others out", "Sie sind groß, zäh und giftig, und die Viren hier passen nicht zu ihnen, also können sie andere verdrängen"],
        deed: ["Strangers from another sea arrive", "Fremde aus einem anderen Meer kommen an"], called: ["You bring strangers in", "Du bringst Fremde herein"],
        told: ["Someone from far away has arrived, hungry, and without a single enemy.", "Jemand von weit her ist angekommen, hungrig und ohne einen einzigen Feind."],
        head: ["Tourists plan to stay", "Touristen wollen bleiben"],
        news: ["They came with a ship nobody saw and asked for the menu. Asked how long they would stay, they divided.", "Sie kamen mit einem Schiff, das niemand sah, und fragten nach der Karte. Auf die Frage, wie lange sie bleiben, teilten sie sich."] },
    Happen { every: 5400.0, lasts: 540.0, whole: true, color: [222, 196, 130],
        name: ["Drought", "Dürre"],
        about: ["No rain falls, no river flows, and the sun steams the sea away, so what is left gets more than twice as salty", "Kein Regen fällt, kein Fluss fließt, und die Sonne lässt das Meer verdampfen, also wird der Rest mehr als doppelt so salzig"],
        good: ["Whoever stands salt gets the sea to themselves, and salty water lifts cells into the light", "Wer Salz verträgt, hat das Meer für sich, und salziges Wasser hebt Zellen ins Licht"],
        bad: ["Salt draws the water out of cells, so they shrink, grow slowly and dry out", "Salz zieht das Wasser aus den Zellen, also schrumpfen sie, wachsen langsam und trocknen aus"],
        deed: ["A drought makes the sea salty", "Eine Dürre macht das Meer salzig"], called: ["You bring a drought", "Du bringst eine Dürre"],
        told: ["Not a cloud for weeks. The sea is thirsty, and so is everyone in it.", "Seit Wochen keine Wolke. Das Meer hat Durst, und alle darin auch."],
        head: ["Rain forgets appointment", "Regen vergisst Termin"],
        news: ["The rain did not come and has not called. Residents complain of a salty taste and tight skin. Those who like it salty call it a spa.", "Der Regen kam nicht und hat nicht angerufen. Bewohner klagen über salzigen Geschmack und spannende Haut. Wer es salzig mag, nennt es Kur."] },
    Happen { every: 26800.0, lasts: 640.0, whole: true, color: [240, 226, 196],
        name: ["Great drying", "Große Austrocknung"],
        about: ["The way to the ocean closes and the sea almost dries up, then the water breaks back in. This happened to the Mediterranean about 6 million years ago", "Der Weg zum Ozean schließt sich, und das Meer trocknet fast aus, dann bricht das Wasser wieder herein. So erging es dem Mittelmeer vor etwa 6 Millionen Jahren"],
        good: ["Those who live through the brine find an empty sea when the water returns", "Wer die Lake übersteht, findet ein leeres Meer vor, wenn das Wasser zurückkehrt"],
        bad: ["The water gets five times as salty, which kills many who can't sleep or keep salt out", "Das Wasser wird fünfmal so salzig, und das tötet viele, die nicht schlafen oder das Salz abwehren können"],
        deed: ["The sea begins to dry up", "Das Meer beginnt auszutrocknen"], called: ["You cut the sea off from the ocean", "Du schneidest das Meer vom Ozean ab"],
        told: ["The door to the ocean has closed. What remains is brine. One day the water will come back, all at once.", "Die Tür zum Ozean ist zu. Was bleibt, ist Lake. Eines Tages kommt das Wasser zurück, alles auf einmal."],
        head: ["Who pulled the plug?", "Wer hat den Stöpsel gezogen?"],
        news: ["Most of the sea has left without saying where it is going. The rest can be used for cooking. Experts expect it back suddenly and advise holding on to something.", "Der größte Teil des Meeres ist gegangen, ohne zu sagen, wohin. Den Rest kann man zum Kochen nehmen. Fachleute erwarten es plötzlich zurück und raten, sich festzuhalten."] },
];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_event_has_its_words_and_numbers() {
        for (i, h) in ALL.iter().enumerate() {
            assert!(h.lasts < h.every && Happen::of(tree::happened(i)).unwrap().0 == i && Happen::of(tree::calling(i)).unwrap().0 == i);
            for w in [h.name, h.about, h.good, h.bad, h.deed, h.called, h.told, h.head, h.news] {
                assert!(!w[0].is_empty() && !w[1].is_empty() && w[0] != w[1], "{w:?}");
            }
        }
        assert!(Happen::of(tree::HATCH).is_none() && Happen::of(tree::CALL_STORM).is_none());
    }
}

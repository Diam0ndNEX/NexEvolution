//! What is known from real life about each gene, part and event, in English and German. Shown below what it does in the game.
use crate::lang::german;

/// The best warmth of an organelle in the game, as life.wgsl has it, and why.
type Best = (&'static str, [&'static str; 2]);
type Fact = (&'static str, [&'static str; 2]);

/// What real life has to say about this, in the player's language.
pub fn fact(name: &str) -> Option<&'static str> {
    FACTS.iter().find(|f| f.0 == name).map(|f| f.1[german() as usize])
}
/// At which warmth it works best, if it has a warmth of its own.
pub fn best(name: &str) -> Option<&'static str> {
    BEST.iter().find(|f| f.0 == name).map(|f| f.1[german() as usize])
}

#[rustfmt::skip]
const BEST: &[Best] = &[
    ("Chloroplasts", ["Best at the warmth its cell is made for. They fail first in heat, a few degrees before the rest", "Am besten bei der Wärme, für die ihre Zelle gemacht ist. In Hitze versagen sie zuerst, ein paar Grad vor dem Rest"]),
    ("Mitochondria", ["Faster with each degree, about twice as fast every 14 degrees. Above 24° they leak more peroxide", "Mit jedem Grad schneller, etwa doppelt so schnell alle 14 Grad. Über 24° tritt mehr Peroxid aus"]),
    ("Nitroplasts", ["Best at about 27°, and hardly at all in cold water", "Am besten bei etwa 27°, in kaltem Wasser fast gar nicht"]),
    ("Ribosomes", ["Below 20° they stall. At 5° they build at half speed", "Unter 20° stocken sie. Bei 5° bauen sie halb so schnell"]),
    ("Microtubules", ["Fall apart below 12°, unless the cell is made for the cold", "Zerfallen unter 12°, wenn die Zelle nicht für Kälte gemacht ist"]),
    ("Centrosome", ["Slow below 12°, where its fibers fall apart", "Langsam unter 12°, wo seine Fasern zerfallen"]),
    ("Lysosomes", ["Digest about twice as fast every 14 degrees", "Verdauen alle 14 Grad etwa doppelt so schnell"]),
    ("Cell membrane", ["Stiff in the cold, so less food gets in. Soft skin helps", "Steif in der Kälte, also kommt weniger Nahrung hinein. Weiche Haut hilft"]),
    ("Exact sugar maker", ["Pays off most above 23°, where the usual one mistakes oxygen for carbon dioxide", "Lohnt sich vor allem über 23°, wo der übliche Sauerstoff mit Kohlendioxid verwechselt"]),
    ("Proteasomes", ["Needed most in heat, when proteins lose their shape", "Am nötigsten in der Hitze, wenn Eiweiße ihre Form verlieren"]),
];

#[rustfmt::skip]
const FACTS: &[Fact] = &[
    ("Size", ["The largest bacterium, Thiomargarita magnifica, is about a centimeter long. You can see it without a microscope", "Das größte Bakterium, Thiomargarita magnifica, ist etwa einen Zentimeter lang. Man sieht es ohne Mikroskop"]),
    ("Long", ["Many bacteria grow into threads when grazers are around, because threads don't fit into their mouths", "Viele Bakterien wachsen zu Fäden, wenn Fresser da sind, denn Fäden passen nicht in deren Mäuler"]),
    ("Arms", ["Haloquadratum, a microbe of salt lakes, is flat and square like a stamp, which gives it much skin for little body", "Haloquadratum, eine Mikrobe aus Salzseen, ist flach und quadratisch wie eine Briefmarke, also viel Haut für wenig Körper"]),
    ("Number of arms", ["Foraminifera of the genus Baculogypsina look like tiny stars. Their shells are the star sand of Japan", "Foraminiferen der Gattung Baculogypsina sehen aus wie winzige Sterne. Ihre Schalen sind Japans Sternsand"]),
    ("Bent", ["Vibrio bacteria are bent like a comma. One of them causes cholera", "Vibrionen sind krumm wie ein Komma. Einer von ihnen verursacht Cholera"]),
    ("Color", ["Water swallows red light first, so red algae live deepest. One was found 268 meters down", "Wasser schluckt rotes Licht zuerst, darum leben Rotalgen am tiefsten. Eine fand man in 268 Metern Tiefe"]),
    ("Cell wall", ["Penicillin kills bacteria by stopping them from mending their wall. Then water bursts them. A few live on without it and divide by wobbling apart", "Penizillin tötet Bakterien, weil sie ihre Wand nicht mehr flicken können. Dann lässt das Wasser sie platzen. Einige leben ohne sie weiter und teilen sich, indem sie auseinanderwabbeln"]),
    ("Cellulose", ["Cellulose is the most common natural polymer on Earth. Cotton is almost nothing else", "Zellulose ist das häufigste natürliche Polymer der Erde. Baumwolle besteht fast nur daraus"]),
    ("Bacterial mesh", ["Your tears contain lysozyme, an enzyme that cuts this very mesh", "Deine Tränen enthalten Lysozym, ein Enzym, das genau dieses Geflecht zerschneidet"]),
    ("Chitin", ["The same material makes the walls of mushrooms and the shells of beetles and crabs", "Aus demselben Stoff sind die Wände von Pilzen und die Panzer von Käfern und Krebsen"]),
    ("Glass", ["Diatoms build houses of glass and make about a fifth of all oxygen from photosynthesis", "Kieselalgen bauen Häuser aus Glas und machen etwa ein Fünftel des Sauerstoffs aus Fotosynthese"]),
    ("Soft skin", ["Cold makes butter hard and leaves oil liquid. Cells in cold water build in more of the oily kind", "Kälte macht Butter hart, Öl bleibt flüssig. Zellen in kaltem Wasser bauen mehr von der öligen Sorte ein"]),
    ("Stiff skin", ["Bacteria change the fats in their skin within hours when it gets warmer", "Bakterien tauschen in wenigen Stunden Fette ihrer Haut aus, wenn es wärmer wird"]),
    ("Double skin", ["Gut bacteria like E. coli have a second skin, which is why many antibiotics can't get in", "Darmbakterien wie E. coli haben eine zweite Haut, darum kommen viele Antibiotika nicht hinein"]),
    ("Slimy coat", ["In 1928 a slimy coat made the difference between harmless and deadly bacteria, and led to the discovery that DNA carries genes", "1928 machte eine Schleimhülle den Unterschied zwischen harmlosen und tödlichen Bakterien und führte zur Entdeckung, dass DNA die Gene trägt"]),
    ("Archaeal skin", ["An archaeon called strain 116 still divides at 121°, the heat in which hospitals sterilize their tools", "Ein Archaeon mit dem Namen Stamm 116 teilt sich noch bei 121°, der Hitze, mit der Kliniken ihr Besteck sterilisieren"]),
    ("Armor plates", ["Dinoflagellates wear plates of cellulose that fit together like a knight's armor", "Panzergeißler tragen Platten aus Zellulose, die zusammenpassen wie eine Ritterrüstung"]),
    ("Chalk shell", ["The white cliffs of Dover are made of the shells of countless coccolithophores", "Die weißen Klippen von Dover bestehen aus den Schalen unzähliger Kalkalgen"]),
    ("Sunscreen", ["A pigment of blue-green algae, scytonemin, absorbs harsh light. Some black fungi grow in the ruined reactor of Chernobyl", "Scytonemin, ein Farbstoff der Blaualgen, schluckt hartes Licht. Schwarze Pilze wachsen im zerstörten Reaktor von Tschernobyl"]),
    ("Light skin", ["Many sea bacteria catch light with one protein, a cousin of the one in our eyes", "Viele Meeresbakterien fangen Licht mit einem einzigen Eiweiß, einem Verwandten dessen in unseren Augen"]),
    ("Vent skin", ["Giant tube worms at hot vents have no mouth. Bacteria inside them live from sulfide and feed them", "Riesenröhrenwürmer an heißen Quellen haben keinen Mund. Bakterien in ihnen leben von Sulfid und ernähren sie"]),
    ("Flagella", ["The motor of a bacterium's flagellum can turn more than a thousand times a second, forward and backward", "Der Motor einer Bakteriengeißel kann sich über tausendmal in der Sekunde drehen, vorwärts und rückwärts"]),
    ("Whip tail", ["Human sperm swim with such a tail, about 50 micrometers long", "Menschliche Spermien schwimmen mit so einem Schwanz, etwa 50 Mikrometer lang"]),
    ("Wavy skin", ["Trypanosomes, which cause sleeping sickness, move with a waving fin along their body", "Trypanosomen, die Erreger der Schlafkrankheit, bewegen sich mit einem wogenden Saum am Körper"]),
    ("Tail in front", ["Euglena pulls itself through the water with its tail in front, like a swimmer doing the crawl", "Das Augentierchen zieht sich mit der Geißel voran durchs Wasser, wie ein Kraulschwimmer"]),
    ("Cilia", ["A Paramecium has thousands of cilia. The same hairs sweep dust out of your lungs", "Ein Pantoffeltierchen hat Tausende Wimpern. Die gleichen Härchen fegen Staub aus deiner Lunge"]),
    ("Hairs in rows", ["Comb jellies are the largest animals that swim with cilia. Their rows of plates shimmer like a rainbow", "Rippenquallen sind die größten Tiere, die mit Wimpern schwimmen. Ihre Plättchenreihen schillern wie ein Regenbogen"]),
    ("Hair legs", ["Euplotes glues its cilia into bundles and walks on them like an insect, without any nerve cell", "Euplotes verklebt seine Wimpern zu Bündeln und läuft darauf wie ein Insekt, ganz ohne Nervenzelle"]),
    ("Actin", ["White blood cells crawl after bacteria with it, and your muscles pull with it. Hungry amoebas and cancer cells drink whole gulps of water with it", "Weiße Blutkörperchen kriechen damit Bakterien hinterher, und deine Muskeln ziehen damit. Hungrige Amöben und Krebszellen trinken damit ganze Schlucke Wasser"]),
    ("Inching", ["Euglena can squeeze through gaps narrower than itself by moving waves along its body", "Das Augentierchen zwängt sich durch Lücken, die schmaler sind als es selbst, indem es Wellen durch den Körper schickt"]),
    ("Glides on slime", ["Myxobacteria glide over their own slime trails in packs and lay new ones for the others", "Myxobakterien gleiten in Rudeln über ihre Schleimspuren und legen neue für die anderen"]),
    ("Floats", ["Blue-green algae fill tiny bubbles of protein with gas, rise to the light and form green carpets", "Blaualgen füllen winzige Eiweißbläschen mit Gas, steigen zum Licht und bilden grüne Teppiche"]),
    ("Stalk", ["The stalk of Vorticella snaps together within a few thousandths of a second, one of the fastest movements in nature", "Der Stiel des Glockentierchens schnellt in wenigen Tausendstelsekunden zusammen, eine der schnellsten Bewegungen der Natur"]),
    ("Food vacuoles", ["Swallowing a cell without digesting it was the beginning of mitochondria, more than 1.5 billion years ago", "Eine Zelle zu verschlucken, ohne sie zu verdauen, war der Anfang der Mitochondrien, vor über 1,5 Milliarden Jahren"]),
    ("Hunts", ["Of the energy in one step of the food chain, only about a tenth reaches the next. So hunters are always few", "Von der Energie einer Stufe der Nahrungskette kommt nur etwa ein Zehntel in der nächsten an. Darum gibt es immer wenige Jäger"]),
    ("Lysosomes", ["Inside, they are as sour as tomato juice. If they leak, the rest of the cell is too mild for their enzymes, so little happens. White blood cells also pump copper into them to kill what they swallowed", "Innen sind sie so sauer wie Tomatensaft. Laufen sie aus, ist der Rest der Zelle zu mild für ihre Enzyme, und es passiert wenig. Weiße Blutkörperchen pumpen auch Kupfer hinein, um Verschlucktes zu töten"]),
    ("Protein enzymes", ["The meat-eating sundew plant digests insects with such enzymes", "Der fleischfressende Sonnentau verdaut Insekten mit solchen Enzymen"]),
    ("Fat enzymes", ["A gram of fat holds more than twice the energy of a gram of sugar", "Ein Gramm Fett enthält mehr als doppelt so viel Energie wie ein Gramm Zucker"]),
    ("Pierces", ["The amoeba Vampyrella cuts a round hole into algae and sucks them empty", "Die Amöbe Vampyrella schneidet ein rundes Loch in Algen und saugt sie aus"]),
    ("Bursts others", ["The golden alga Prymnesium pours out poison that bursts its neighbours, and sometimes kills whole ponds of fish", "Die Goldalge Prymnesium lässt Gift aus, das Nachbarn platzen lässt und manchmal ganze Teiche voller Fische tötet"]),
    ("Bites off pieces", ["Some amoebas nibble living cells to death bite by bite. Biologists call it trogocytosis", "Manche Amöben knabbern lebende Zellen Biss für Biss zu Tode. Biologen nennen das Trogozytose"]),
    ("Hunts in groups", ["Myxococcus bacteria hunt like a wolf pack and dissolve their prey together", "Myxokokken jagen wie ein Wolfsrudel und lösen ihre Beute gemeinsam auf"]),
    ("Digests outside", ["Every mushroom eats this way. The part you see is only the fruit of a huge net in the ground", "So frisst jeder Pilz. Was man sieht, ist nur die Frucht eines riesigen Netzes im Boden"]),
    ("Lives on leftovers", ["In the seabed, whole chains of microbes live from what the last one couldn't use", "Im Meeresboden leben ganze Ketten von Mikroben von dem, was die vorige nicht nutzen konnte"]),
    ("Thorough feeding", ["Pelagibacter lives in the poorest water of the open sea, and may be the most common living thing on Earth", "Pelagibacter lebt im ärmsten Wasser des offenen Meeres und ist vielleicht das häufigste Lebewesen der Erde"]),
    ("Eats its own", ["Hungry Blepharisma turn into giants that eat their own kind", "Hungrige Blepharismen verwandeln sich in Riesen, die ihre eigene Art fressen"]),
    ("Cuts cellulose", ["Cows can't do it. Microbes in their stomachs do it for them", "Kühe können das nicht. Mikroben in ihrem Magen erledigen es für sie"]),
    ("Cuts bacterial mesh", ["Alexander Fleming found the enzyme lysozyme in his own runny nose, years before penicillin", "Alexander Fleming fand das Enzym Lysozym in seinem eigenen Schnupfen, Jahre vor dem Penizillin"]),
    ("Cuts chitin", ["Billions of tons of chitin sink through the sea each year. Bacteria eat nearly all of it", "Milliarden Tonnen Chitin sinken jedes Jahr durchs Meer. Bakterien fressen fast alles davon"]),
    ("Cuts glass", ["Copepods bite diatoms open with teeth that are tipped with silica themselves", "Ruderfußkrebse knacken Kieselalgen mit Zähnen, deren Spitzen selbst aus Kieselsäure sind"]),
    ("Parasite", ["Perhaps 40% of all known animal species are parasites. Bdellovibrio bores into other bacteria and eats them from within", "Vielleicht 40 % aller bekannten Tierarten sind Parasiten. Bdellovibrio bohrt sich in andere Bakterien und frisst sie von innen auf"]),
    ("Spikes", ["Some green algae grow spines within days once they smell water in which water fleas have lived", "Manche Grünalgen bekommen in wenigen Tagen Stacheln, sobald sie Wasser riechen, in dem Wasserflöhe gelebt haben"]),
    ("Darts", ["Paramecium fires thousands of little needles when a hunter touches it", "Das Pantoffeltierchen verschießt Tausende kleine Nadeln, wenn ein Jäger es berührt"]),
    ("Venom", ["The toxin of red tides collects in mussels. One bad meal can paralyse a human", "Das Gift der Roten Tiden sammelt sich in Muscheln. Eine einzige Mahlzeit kann einen Menschen lähmen"]),
    ("Antidote", ["Bacteria that make antibiotics carry the antidote, or they would kill themselves. Others borrow the gene. They pass it on through a hair-thin bridge, which was found in 1946", "Bakterien, die Antibiotika machen, tragen das Gegenmittel, sonst brächten sie sich selbst um. Andere borgen sich das Gen. Sie geben es durch eine haarfeine Brücke weiter, die 1946 entdeckt wurde"]),
    ("Snap muscles", ["Spirostomum shrinks to less than half its length in five thousandths of a second", "Spirostomum schrumpft in fünf Tausendstelsekunden auf weniger als die halbe Länge"]),
    ("Alarm light", ["Sea sparkle makes waves glow blue at night. The flash may call the enemies of the attacker. Shining bacteria once lit up a stretch of sea near Java as large as Iceland, for two weeks", "Meeresleuchttierchen lassen Wellen nachts blau leuchten. Der Blitz ruft vielleicht die Feinde des Angreifers. Leuchtende Bakterien erhellten einmal ein Stück Meer bei Java, das so groß wie Island war, zwei Wochen lang"]),
    ("Tough filaments", ["Your hair and nails are made of such filaments", "Deine Haare und Nägel bestehen aus solchen Fasern"]),
    ("Cutting enzymes", ["This is where CRISPR comes from, the tool with which people now change genes", "Daher kommt CRISPR, das Werkzeug, mit dem Menschen heute Gene verändern"]),
    ("Skin mark", ["Viruses need a certain mark to enter. People who lack the mark CCR5 can hardly catch HIV", "Viren brauchen ein bestimmtes Merkmal, um einzudringen. Menschen ohne das Merkmal CCR5 bekommen kaum HIV"]),
    ("Alarm smell", ["Wounded algae let out a smell of the sea, and others nearby arm themselves", "Verletzte Algen geben einen Geruch nach Meer ab, und andere in der Nähe wappnen sich"]),
    ("Slime mat", ["The plaque on your teeth is such a mat. The oldest traces of life, stromatolites, were built by mats too. Though all its cells have the same genes, some make slime, some swim and some sleep. In a starving slime mold about one cell in five dies in the stalk that carries the spores. Cable bacteria in mud carry electricity over centimeters", "Der Belag auf deinen Zähnen ist so eine Matte. Auch die ältesten Lebensspuren, Stromatolithen, stammen von Matten. Obwohl alle Zellen darin die gleichen Gene haben, machen manche Schleim, manche schwimmen und manche schlafen. In einem hungernden Schleimpilz stirbt etwa jede fünfte Zelle im Stiel, der die Sporen trägt. Kabelbakterien im Schlamm leiten Strom über Zentimeter"]),
    ("Eyespot", ["The spot of Euglena is no eye. It shades a sensor, so the cell feels where the light comes from", "Der Fleck des Augentierchens ist kein Auge. Er beschattet einen Sensor, so spürt die Zelle, woher das Licht kommt"]),
    ("Cup eye", ["Some dinoflagellates have an eye with a lens and a kind of retina, all inside a single cell", "Manche Panzergeißler haben ein Auge mit Linse und einer Art Netzhaut, alles in einer einzigen Zelle"]),
    ("Small brain", ["Sea squirts have a brain as larvae. Once they settle on a rock, they digest most of it", "Seescheiden haben als Larve ein Gehirn. Sitzen sie einmal fest, verdauen sie das meiste davon"]),
    ("Clock for day and night", ["Even blue-green algae have an inner clock. Three of its proteins go on ticking in a test tube", "Sogar Blaualgen haben eine innere Uhr. Drei ihrer Eiweiße ticken im Reagenzglas weiter"]),
    ("Learns from fear", ["The slime mold Physarum, a single cell, learns to ignore a bitter but harmless bridge", "Der Schleimpilz Physarum, eine einzige Zelle, lernt, eine bittere, aber harmlose Brücke nicht mehr zu fürchten"]),
    ("Learns quickly", ["Stentor, a single cell, ducks at the first knocks and later stops caring", "Das Trompetentierchen, eine einzige Zelle, duckt sich bei den ersten Stößen und kümmert sich später nicht mehr darum"]),
    ("Own smell", ["Bacteria tell their relatives from strangers by signals, and some attack all who lack the right one", "Bakterien erkennen Verwandte an Signalen, und manche greifen alle an, denen das richtige fehlt"]),
    ("Mitochondria", ["They were free bacteria once and still have DNA of their own. Yours came from your mother alone", "Sie waren einst freie Bakterien und haben noch eigene DNA. Deine stammen allein von deiner Mutter"]),
    ("Thrifty mitochondria", ["Hummingbirds have the most crowded mitochondria known. How well they work helps decide how long animals live", "Kolibris haben die am dichtesten gepackten Mitochondrien. Wie gut sie arbeiten, entscheidet mit, wie alt Tiere werden"]),
    ("Hydrogenosomes", ["Loricifera, tiny animals in the salty deep of the Mediterranean, may live their whole life without oxygen thanks to them", "Loricifera, winzige Tiere in der salzigen Tiefe des Mittelmeers, leben dank ihnen vielleicht ganz ohne Sauerstoff"]),
    ("Mitosomes", ["The gut parasite Giardia has them. They no longer give energy, but still make a part that enzymes need", "Der Darmparasit Giardia hat sie. Sie geben keine Energie mehr, bauen aber noch ein Teil, das Enzyme brauchen"]),
    ("Chloroplasts", ["They were blue-green algae once. A sea slug, Elysia, steals them from algae and lives from light for months", "Sie waren einst Blaualgen. Die Meeresschnecke Elysia stiehlt sie aus Algen und lebt monatelang von Licht"]),
    ("Chromatophores", ["The amoeba Paulinella swallowed a blue-green alga only about 100 million years ago. That is how chloroplasts begin", "Die Amöbe Paulinella verschluckte erst vor etwa 100 Millionen Jahren eine Blaualge. So fangen Chloroplasten an"]),
    ("Nitroplasts", ["Discovered in 2024. Until then, nobody knew an organelle that takes nitrogen from the air", "Entdeckt 2024. Bis dahin kannte niemand ein Organell, das Stickstoff aus der Luft holt"]),
    ("Exact sugar maker", ["Rubisco, the enzyme behind it, is so slow that plants need heaps of it. It may be the most common protein on Earth", "Rubisco, das Enzym dahinter, ist so langsam, dass Pflanzen Unmengen brauchen. Es ist vielleicht das häufigste Eiweiß der Erde"]),
    ("Eats methane", ["Microbes in the seabed eat most of the methane that rises there, before it can warm the air", "Mikroben im Meeresboden fressen das meiste Methan, das dort aufsteigt, bevor es die Luft wärmen kann"]),
    ("Lives from ammonium", ["Such microbes clean the water of every good aquarium", "Solche Mikroben reinigen das Wasser jedes guten Aquariums"]),
    ("Lives from iron", ["Iron bacteria on the wreck of the Titanic hang from it like icicles of rust. Other bacteria build chains of magnets from iron, found by chance in 1975 when some kept swimming north under the microscope", "Eisenbakterien hängen am Wrack der Titanic wie Eiszapfen aus Rost. Andere Bakterien bauen aus Eisen Ketten von Magneten. Das fiel 1975 zufällig auf, weil manche unter dem Mikroskop immer nach Norden schwammen"]),
    ("Makes methane", ["Microbes in one cow make hundreds of liters of methane a day", "Die Mikroben in einer Kuh machen am Tag Hunderte Liter Methan"]),
    ("Nucleus", ["About two meters of DNA are packed into each nucleus of your body", "In jeden Zellkern deines Körpers sind etwa zwei Meter DNA gepackt"]),
    ("Large second nucleus", ["Paramecium works with a large nucleus and keeps a small one only for its children", "Das Pantoffeltierchen arbeitet mit einem großen Kern und hebt einen kleinen nur für die Kinder auf"]),
    ("Many nuclei", ["The alga Caulerpa grows several meters long and is still a single cell with countless nuclei", "Die Alge Caulerpa wird mehrere Meter lang und ist doch eine einzige Zelle mit unzähligen Kernen"]),
    ("Storage vacuole", ["In a ripe plant cell, the vacuole can fill nine tenths of the room. Thiomargarita, a bacterium as large as a grain of sand, is almost nothing but a tank of nitrate", "In einer reifen Pflanzenzelle kann die Vakuole neun Zehntel des Platzes füllen. Thiomargarita, ein Bakterium groß wie ein Sandkorn, besteht fast nur aus einem Nitrat-Tank"]),
    ("Oil stores", ["Our crude oil comes from the fat of plankton that sank millions of years ago", "Unser Erdöl stammt aus dem Fett von Plankton, das vor Millionen Jahren absank"]),
    ("Nitrogen stores", ["Thiomargarita, the sulfur pearl of Namibia, holds its breath with a huge bubble of nitrate", "Thiomargarita, die Schwefelperle Namibias, hält mit einer riesigen Blase voller Nitrat die Luft an"]),
    ("Water pump", ["A Paramecium pumps out its own volume of water in less than an hour", "Ein Pantoffeltierchen pumpt in weniger als einer Stunde so viel Wasser hinaus, wie es selbst groß ist"]),
    ("Many small pumps", ["Amoeba proteus fuses many small bubbles into its pump and needs them all in fresh water", "Amoeba proteus verschmilzt viele kleine Bläschen zu ihrer Pumpe und braucht sie alle im Süßwasser"]),
    ("Cell membrane", ["It is only about 7 millionths of a millimeter thick. Ten thousand of them make a sheet of paper", "Sie ist nur etwa 7 Millionstel Millimeter dick. Zehntausend davon sind so dick wie ein Blatt Papier"]),
    ("Nucleolus", ["It has no skin. It is a drop that forms by itself, like oil in water", "Er hat keine Haut. Er ist ein Tropfen, der sich von selbst bildet, wie Öl in Wasser"]),
    ("Ribosomes", ["All life has them. A bacterium's ribosome strings up to 20 amino acids together every second", "Alles Leben hat sie. Ein Ribosom eines Bakteriums reiht bis zu 20 Aminosäuren pro Sekunde aneinander"]),
    ("Rough ER", ["Its membranes are often more than half of all membrane in an animal cell", "Seine Membranen sind zusammen mit dem glatten ER oft mehr als die Hälfte aller Membranen einer Tierzelle"]),
    ("Smooth ER", ["In your liver, it breaks down alcohol and medicine. In your muscles, its calcium starts every movement", "In deiner Leber baut es Alkohol und Medikamente ab. In deinen Muskeln löst sein Kalzium jede Bewegung aus"]),
    ("Golgi", ["Camillo Golgi saw it in 1898. For decades, others believed it was only a stain", "Camillo Golgi sah ihn 1898. Jahrzehntelang hielten andere ihn nur für einen Farbfleck"]),
    ("Peroxisomes", ["The light of a firefly is made in them", "In ihnen entsteht das Licht der Glühwürmchen"]),
    ("Proteasomes", ["They only shred what carries a tag. The discovery of that tag won the Nobel Prize in 2004", "Sie zerkleinern nur, was ein Etikett trägt. Für die Entdeckung des Etiketts gab es 2004 den Nobelpreis"]),
    ("Microtubules", ["Little motors walk along them, step by step, and pull loads many times their size", "Kleine Motoren laufen Schritt für Schritt darauf entlang und ziehen Lasten, die viel größer sind als sie"]),
    ("Centrosome", ["Flowering plants divide well without one", "Blütenpflanzen teilen sich gut ohne eines"]),
    ("Ion pumps", ["About a fifth of the energy your body uses at rest goes into them", "Etwa ein Fünftel der Energie, die dein Körper in Ruhe verbraucht, geht in sie"]),
    ("Likes warmth", ["Snow algae color old snow red and live at 0°. Others live in hot springs at 70°", "Schneealgen färben alten Schnee rot und leben bei 0°. Andere leben in heißen Quellen bei 70°"]),
    ("Helper proteins", ["Heat shock proteins were found in 1962, when somebody turned an incubator of flies too warm by accident. When yeast divides, clumped protein stays in the mother and the daughter starts young", "Hitzeschockproteine fand man 1962, weil jemand einen Brutschrank mit Fliegen aus Versehen zu warm stellte. Wenn Hefe sich teilt, bleibt verklumptes Eiweiß in der Mutter, und die Tochter beginnt jung"]),
    ("DNA repair", ["Deinococcus survives a thousand times the rays that kill a human, because it puts its broken DNA together again", "Deinococcus übersteht das Tausendfache der Strahlen, die einen Menschen töten, weil es seine zerbrochene DNA wieder zusammensetzt"]),
    ("Tough spore", ["Spores of bacteria survived six years in open space on the outside of a satellite", "Bakteriensporen überlebten sechs Jahre im offenen Weltraum an der Außenseite eines Satelliten"]),
    ("Breathes nitrate", ["Some foraminifera in the seabed do it, too, and they are not bacteria at all", "Auch manche Foraminiferen im Meeresboden können das, und sie sind gar keine Bakterien"]),
    ("Breathes sulfate", ["The smell of rotten eggs at a mudflat comes from them", "Der Geruch nach faulen Eiern im Watt kommt von ihnen"]),
    ("Makes alcohol", ["Goldfish do it as well. In winter under the ice, they breathe out alcohol", "Goldfische können das auch. Im Winter unter dem Eis atmen sie Alkohol aus"]),
    ("Makes gas", ["The holes in Swiss cheese are bubbles of gas that bacteria made", "Die Löcher im Schweizer Käse sind Gasblasen, die Bakterien gemacht haben"]),
    ("Stands salt", ["Salt-loving archaea color salt lakes pink. Flamingos get their color from the food they find there", "Salzliebende Archaeen färben Salzseen rosa. Flamingos haben ihre Farbe von der Nahrung dort"]),
    ("Stands pressure", ["Microbes live at the bottom of the Mariana Trench, almost 11 kilometers down, and some can't grow without the pressure", "Mikroben leben am Grund des Marianengrabens, fast 11 Kilometer tief, und manche wachsen ohne den Druck gar nicht"]),
    ("Lifespan", ["Bacteria deep below the seabed may divide only once in centuries", "Bakterien tief unter dem Meeresboden teilen sich vielleicht nur alle paar Jahrhunderte"]),
    ("Careful division", ["When you copy your DNA, only about one letter in a billion stays wrong", "Wenn deine DNA kopiert wird, bleibt nur etwa einer von einer Milliarde Buchstaben falsch"]),
    ("Hasty division", ["Vibrio natriegens can divide in under ten minutes", "Vibrio natriegens kann sich in unter zehn Minuten teilen"]),
    ("Mixing genes", ["Yeast does it when it goes hungry. The ciliate Tetrahymena has seven sexes", "Hefe tut es, wenn sie hungert. Der Einzeller Tetrahymena hat sieben Geschlechter"]),
    ("Docks to partners", ["Lichens are such partners: a fungus that builds and an alga that feeds. A cell in the gut of a termite is rowed by thousands of bacteria on its skin", "Flechten sind solche Partner: ein Pilz, der baut, und eine Alge, die ernährt. Eine Zelle im Darm einer Termite wird von Tausenden Bakterien auf ihrer Haut gerudert"]),
    ("Shares", ["Corals turn white when they lose the algae in them, and then starve", "Korallen werden weiß, wenn sie die Algen in sich verlieren, und verhungern dann"]),
    ("Remembers cheaters", ["Soybeans cut off the oxygen of root bacteria that don't deliver any nitrogen", "Sojabohnen drehen Wurzelbakterien, die keinen Stickstoff liefern, den Sauerstoff ab"]),
    ("Jumping genes", ["Almost half of your DNA comes from them. Barbara McClintock found them in colorful corn. In some sea cells they are tiny viruses that rescue the neighbors from a giant one", "Fast die Hälfte deiner DNA stammt von ihnen. Barbara McClintock fand sie in buntem Mais. Bei manchen Meereszellen sind es winzige Viren, die die Nachbarn vor einem Riesenvirus retten"]),
    ("Storm", ["Lightning makes nitrate from the air, and hurricanes leave trails of blooming algae that satellites can see", "Blitze machen aus Luft Nitrat, und Wirbelstürme hinterlassen Spuren blühender Algen, die man vom Satelliten sieht"]),
    ("Meteor", ["The one that ended the dinosaurs 66 million years ago left a crater of about 180 kilometers", "Der, der vor 66 Millionen Jahren die Dinosaurier auslöschte, hinterließ einen Krater von etwa 180 Kilometern"]),
    ("Eruption", ["In 1815, Tambora threw up so much ash that the next year had no summer in Europe", "1815 schleuderte der Tambora so viel Asche hoch, dass das nächste Jahr in Europa keinen Sommer hatte"]),
    ("Earthquake", ["When Panama closed the way between two oceans about 3 million years ago, shrimps on both sides became different species", "Als Panama vor etwa 3 Millionen Jahren den Weg zwischen zwei Ozeanen schloss, wurden Garnelen auf beiden Seiten zu verschiedenen Arten"]),
    ("Landslide", ["About 8,000 years ago, a piece of Norway's seabed the size of Iceland slid down and sent a giant wave to Scotland", "Vor etwa 8.000 Jahren rutschte vor Norwegen ein Stück Meeresgrund so groß wie Island ab und schickte eine Riesenwelle nach Schottland"]),
    ("Ice age", ["20,000 years ago, the sea stood about 120 meters lower than today", "Vor 20.000 Jahren stand das Meer etwa 120 Meter tiefer als heute"]),
    ("Warm age", ["56 million years ago the Earth warmed by at least 5 degrees within a few thousand years, and much life in the deep died out", "Vor 56 Millionen Jahren wurde die Erde in wenigen Tausend Jahren um mindestens 5 Grad wärmer, und viel Leben in der Tiefe starb aus"]),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_that_is_explained_has_a_fact() {
        for name in crate::why::names() {
            assert!(fact(name).is_some(), "no real fact about {name}");
        }
        for f in FACTS.iter().chain(BEST) {
            assert!(crate::why::why(f.0).is_some(), "{} is explained nowhere", f.0);
            assert!(f.1.iter().all(|t| !t.contains('\u{2014}') && !t.is_empty()), "{}", f.0);
        }
    }
}

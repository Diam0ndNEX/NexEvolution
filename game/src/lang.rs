//! English and German. The code holds the English text, and the table below its translation.
use std::{
    collections::HashMap,
    fmt::Display,
    sync::{
        atomic::{AtomicBool, Ordering},
        OnceLock,
    },
};

static GERMAN: AtomicBool = AtomicBool::new(false);

pub fn german() -> bool {
    GERMAN.load(Ordering::Relaxed)
}
pub fn set_german(on: bool) {
    GERMAN.store(on, Ordering::Relaxed);
}

/// The text in the player's language.
pub fn tr(en: &'static str) -> &'static str {
    static MAP: OnceLock<HashMap<&str, &str>> = OnceLock::new();
    if !german() {
        return en;
    }
    MAP.get_or_init(|| WORDS.iter().copied().collect()).get(en).copied().unwrap_or(en)
}
/// The same, with each {} filled in, in order.
pub fn fill(en: &'static str, with: &[&dyn Display]) -> String {
    let mut parts = tr(en).split("{}");
    let mut out = parts.next().unwrap_or_default().to_string();
    for (n, p) in parts.enumerate() {
        if let Some(w) = with.get(n) {
            out += &w.to_string();
        }
        out += p;
    }
    out
}
/// 12,345 in English and 12.345 in German.
pub fn thousands(n: u32) -> String {
    let s = n.to_string();
    let mut o = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            o.push(if german() { '.' } else { ',' });
        }
        o.push(c);
    }
    o
}
/// "1 cell" or "1,234 cells".
pub fn cells(n: u32) -> String {
    if n == 1 {
        tr("1 cell").into()
    } else {
        fill("{} cells", &[&thousands(n)])
    }
}
/// One digit after the point, or the comma.
pub fn tenths(v: f32) -> String {
    let s = format!("{v:.1}");
    if german() {
        s.replace('.', ",")
    } else {
        s
    }
}

#[rustfmt::skip]
const WORDS: &[(&str, &str)] = &[
    // Wallpaper
    ("As wallpaper", "Als Hintergrund"),
    ("The game closes, and this world lives on behind the icons of your desktop. Start the game to bring it back.", "Das Spiel schließt sich, und diese Welt lebt hinter den Symbolen deines Desktops weiter. Starte das Spiel, um sie zurückzuholen."),
    ("Could not start the wallpaper: {}", "Der Hintergrund konnte nicht starten: {}"),
    // Challenges
    ("Challenges", "Herausforderungen"),
    ("Seas with a goal. You may heal, remove and change genes, but not add or divide cells.", "Meere mit einem Ziel. Du darfst heilen, entfernen und Gene ändern, aber keine Zellen hinzufügen oder teilen."),
    ("The first thousand", "Die ersten Tausend"),
    ("A single cell is alone in the sea. Bring its family to 1,000 cells.", "Eine einzige Zelle ist allein im Meer. Bring ihre Familie auf 1.000 Zellen."),
    ("The first green", "Das erste Grün"),
    ("Only simple cells live here. Let 1,000 plants evolve from them.", "Hier leben nur einfache Zellen. Lass aus ihnen 1.000 Pflanzen entstehen."),
    ("Many branches", "Viele Zweige"),
    ("Let 15 species that evolved in your sea live at the same time.", "Lass 15 Arten gleichzeitig leben, die in deinem Meer entstanden sind."),
    ("Room for everyone", "Platz für alle"),
    ("Keep plants, grazers, hunters and simple cells alive for 10 hours.", "Halte Pflanzen, Weidegänger, Jäger und einfache Zellen 10 Stunden lang am Leben."),
    ("Hunters in the ice", "Jäger im Eis"),
    ("An icy sea without warm shallows. Keep its hunters alive for 5 hours.", "Ein eisiges Meer ohne warmes Flachwasser. Halte seine Jäger 5 Stunden lang am Leben."),
    ("Life at the springs", "Leben an den Quellen"),
    ("A deep sea with hot springs, where plants push the simple cells aside. Bring the simple cells to 6,000.", "Ein tiefes Meer mit heißen Quellen, in dem Pflanzen die einfachen Zellen verdrängen. Bring die einfachen Zellen auf 6.000."),
    ("{} of {} cells", "{} von {} Zellen"),
    ("{} of {} species", "{} von {} Arten"),
    ("{} of {}", "{} von {}"),
    ("Done in {}", "Geschafft in {}"),
    ("Not in a challenge: here, life has to multiply on its own", "Nicht in einer Herausforderung: Hier muss sich das Leben selbst vermehren"),
    ("{}: done in {}, your best time! All powers are free again.", "{}: geschafft in {}, deine Bestzeit! Alle Kräfte sind wieder frei."),
    ("{}: done in {}! All powers are free again.", "{}: geschafft in {}! Alle Kräfte sind wieder frei."),
    ("Lost. Go back in the history, or begin the challenge again.", "Verloren. Geh in der Geschichte zurück oder beginne die Herausforderung neu."),
    // Start menu
    ("Many cells", "Viele Zellen"),
    ("One single cell", "Eine einzige Zelle"),
    ("Early life", "Frühes Leben"),
    ("Full cells", "Volle Zellen"),
    ("My own pick", "Eigene Auswahl"),
    ("Simple cells like the first on Earth: a membrane, ribosomes and loose DNA", "Einfache Zellen wie die ersten auf der Erde: eine Membran, Ribosomen und lose DNA"),
    ("Plants, grazers and hunters with every organelle they need", "Pflanzen, Weidegänger und Jäger mit allen Organellen, die sie brauchen"),
    ("Choose which organelles the first cells have", "Wähle, welche Organellen die ersten Zellen haben"),
    ("How fast genes change", "Wie schnell sich Gene ändern"),
    ("Never", "Nie"),
    ("Slowly", "Langsam"),
    ("Normal", "Normal"),
    ("Wildly", "Wild"),
    ("Random", "Zufall"),
    ("Yes", "Ja"),
    ("No", "Nein"),
    ("Keep watching", "Weiter zusehen"),
    ("Makes another sea at random, within your filters", "Erschafft ein anderes zufälliges Meer, das zu deinen Filtern passt"),
    ("Quit", "Beenden"),
    ("Your worlds", "Deine Welten"),
    ("World age {}, {} cells", "Weltalter {}, {} Zellen"),
    ("{}, {} MB on disk", "{}, {} MB Speicherplatz"),
    ("Continue", "Fortsetzen"),
    ("Delete", "Löschen"),
    ("Really delete?", "Wirklich löschen?"),
    ("Removes this world and all its saved moments for good", "Entfernt diese Welt und alle gespeicherten Momente für immer"),
    ("just now", "gerade eben"),
    ("{} min ago", "vor {} Min."),
    ("{} h ago", "vor {} Std."),
    ("{} days ago", "vor {} Tagen"),
    ("1 day ago", "vor 1 Tag"),
    // Areas
    ("Sunny shallows", "Sonniges Flachwasser"),
    ("Dark deep", "Dunkle Tiefe"),
    ("Hot vents", "Heiße Quellen"),
    ("Icy water", "Eiswasser"),
    ("Salty pools", "Salzbecken"),
    ("Rocks and caves", "Felsen und Höhlen"),
    ("Bright and warm. Plants grow fastest here", "Hell und warm. Hier wachsen Pflanzen am schnellsten"),
    ("Cold and nearly dark. Food only sinks in from above", "Kalt und fast dunkel. Nahrung sinkt nur von oben herab"),
    ("Hot springs on the seabed feed life that needs no light", "Heiße Quellen am Meeresboden ernähren Leben, das kein Licht braucht"),
    ("Under the ice, all life runs slower", "Unter dem Eis läuft alles Leben langsamer"),
    ("Heavy brine in hollows of the seabed pulls the water out of cells", "Schwere Salzlake in Mulden am Meeresboden zieht den Zellen das Wasser heraus"),
    ("Shelter, narrow tunnels and dark corners", "Schutz, enge Tunnel und dunkle Ecken"),
    // Overview
    ("{} h {} min", "{} Std. {} Min."),
    ("All life has died. The water lives on.", "Alles Leben ist gestorben. Das Wasser bleibt."),
    ("Born {}   Eaten {}   Starved {}   Old age {}", "Geboren {}   Gefressen {}   Verhungert {}   Alter {}"),
    ("{} resting in cysts", "{} ruhen in Zysten"),
    ("Matter: every atom accounted for", "Materie: kein Atom fehlt"),
    ("Matter: the count has changed", "Materie: die Zahl hat sich geändert"),
    ("Plant-like", "Pflanzen"),
    ("Grazer", "Weidegänger"),
    ("Hunter", "Jäger"),
    ("Simple cell", "Einfache Zellen"),
    // Heat maps
    ("Heat maps", "Heatmaps"),
    ("No map", "Keine Karte"),
    ("Warmth", "Wärme"),
    ("Nitrogen", "Stickstoff"),
    ("Little", "Wenig"),
    ("Much", "Viel"),
    // Time bar
    ("Day {}, {}", "Tag {}, {}"),
    ("Night {}, {}", "Nacht {}, {}"),
    ("spring", "Frühling"),
    ("summer", "Sommer"),
    ("autumn", "Herbst"),
    ("winter", "Winter"),
    ("Play", "Weiter"),
    ("Pause", "Pause"),
    ("Turbo", "Turbo"),
    ("As fast as your graphics card can go, for leaving the world alone. The picture updates 5 times a second.", "So schnell deine Grafikkarte kann, wenn du die Welt allein lässt. Das Bild wird 5-mal pro Sekunde erneuert."),
    ("Menu", "Menü"),
    ("running at {}×", "läuft mit {}×"),
    ("Saving", "Speichert"),
    ("Could not save the world: {}", "Die Welt konnte nicht gespeichert werden: {}"),
    ("Could not open this world: {}", "Diese Welt konnte nicht geöffnet werden: {}"),
    ("the save is damaged", "der Spielstand ist beschädigt"),
    // Rewind
    ("Go back to a saved moment", "Zu einem gespeicherten Moment zurück"),
    ("The world saves itself every two minutes. The present is saved too, so you can return to it.", "Die Welt speichert sich alle zwei Minuten. Auch die Gegenwart wird gespeichert, du kannst also zu ihr zurück."),
    ("Go there", "Dorthin"),
    // Recap
    ("While you were away", "Während du weg warst"),
    ("{} passed in the world, in {} of your time.", "In der Welt sind {}, bei dir {} vergangen."),
    ("Before", "Vorher"),
    ("Now", "Jetzt"),
    ("Lowest", "Tiefststand"),
    ("Highest", "Höchststand"),
    ("{} were born. {} were eaten, {} starved and {} died of old age.", "{} wurden geboren. {} wurden gefressen, {} verhungerten und {} starben an Altersschwäche."),
    ("New species: {}. Species that died out: {}.", "Neue Arten: {}. Ausgestorbene Arten: {}."),
    ("At {}: {} evolved from {}", "Bei {}: {} ist aus {} entstanden"),
    ("At {}: a swallowed cell lived on inside its eater", "Bei {}: eine verschluckte Zelle lebte in ihrem Fresser weiter"),
    ("At {}: {} died out ({})", "Bei {}: {} ist ausgestorben ({})"),
    ("At {}: the last living cell died", "Bei {}: die letzte lebende Zelle starb"),
    // Family tree
    ("Family tree", "Stammbaum"),
    ("{} species alive, {} in the whole story", "{} Arten leben, {} in der ganzen Geschichte"),
    ("Time runs from left to right. A line ends where its species died out, and the number is how many cells live now.", "Die Zeit läuft von links nach rechts. Eine Linie endet, wo ihre Art ausstarb. Die Zahl zeigt, wie viele Zellen jetzt leben."),
    ("Appeared at {}", "Entstanden bei {}"),
    ("Died out at {}", "Ausgestorben bei {}"),
    ("died out at {}", "ausgestorben bei {}"),
    ("At most {} cells at once", "Höchstens {} Zellen gleichzeitig"),
    // Inspector
    ("This cell has died.", "Diese Zelle ist gestorben."),
    ("Follow", "Folgen"),
    ("Heal", "Heilen"),
    ("Divide", "Teilen"),
    ("Copy", "Kopieren"),
    ("Remove", "Entfernen"),
    ("Save genes", "Gene sichern"),
    ("Full health and energy, without poison. Old cells become young again", "Volle Gesundheit und Energie, ohne Gift. Alte Zellen werden wieder jung"),
    ("It divides right away, whether it is ready or not", "Sie teilt sich sofort, ob sie bereit ist oder nicht"),
    ("Put copies of it anywhere in the water, with all it has learned", "Setze Kopien von ihr irgendwo ins Wasser, mit allem, was sie gelernt hat"),
    ("Keep its genes in the gene bank, for every world", "Bewahre ihre Gene in der Genbank auf, für jede Welt"),
    ("It dies, and its matter goes back into the water", "Sie stirbt, und ihre Materie geht zurück ins Wasser"),
    ("Healed", "Geheilt"),
    ("The genes of {} are in the gene bank", "Die Gene von {} sind in der Genbank"),
    ("Could not save the genes: {}", "Die Gene konnten nicht gespeichert werden: {}"),
    ("Click to heal the cells in the ring", "Klicke, um die Zellen im Ring zu heilen"),
    ("Click, and the cells in the ring divide", "Klicke, und die Zellen im Ring teilen sich"),
    ("Click to remove the cells in the ring", "Klicke, um die Zellen im Ring zu entfernen"),
    ("Click to add 1 cell", "Klicke, um 1 Zelle hinzuzufügen"),
    ("Click to add {} cells", "Klicke, um {} Zellen hinzuzufügen"),
    ("Scroll changes the size, Esc puts it away.", "Scrollen ändert die Größe, Esc legt es weg."),
    ("Genes", "Gene"),
    ("Share of the body", "Anteil am Körper"),
    ("The whole cell", "Die ganze Zelle"),
    ("Size", "Größe"),
    ("Lifespan", "Lebensdauer"),
    ("Color", "Farbe"),
    ("Hunts", "Jagt"),
    ("Light skin", "Lichthaut"),
    ("Vent skin", "Quellenhaut"),
    ("Drag a line to change a gene", "Ziehe an einer Linie, um ein Gen zu ändern"),
    ("Its way of life becomes: {}. ", "Neue Lebensweise: {}. "),
    ("It starts a new species. ", "Sie begründet eine neue Art. "),
    ("The cell rebuilds itself bit by bit, as its old parts wear out.", "Die Zelle baut sich nach und nach um, wenn ihre alten Teile verschleißen."),
    ("Give it these genes", "Gene übergeben"),
    ("Undo", "Rückgängig"),
    ("It has its new genes", "Sie hat ihre neuen Gene"),
    ("Gene bank", "Genbank"),
    ("Choose genes, then click in the water to put new cells there.", "Wähle Gene und klicke dann ins Wasser, um dort neue Zellen einzusetzen."),
    ("Saved genes", "Gesicherte Gene"),
    ("Species of this world", "Arten dieser Welt"),
    ("Nothing here yet. Click a cell and save its genes.", "Noch nichts da. Klicke eine Zelle an und sichere ihre Gene."),
    ("Bring life back", "Leben zurückbringen"),
    ("{}, generation {}, {} old", "{}, Generation {}, Alter {}"),
    ("Resting in a cyst until food comes", "Ruht in einer Zyste, bis Nahrung kommt"),
    ("Dividing", "Teilt sich"),
    ("Starving", "Verhungert"),
    ("Digesting a meal", "Verdaut eine Mahlzeit"),
    ("Swimming", "Schwimmt"),
    ("Drifting", "Treibt"),
    ("Life", "Leben"),
    ("Organelles", "Organellen"),
    ("Chemistry", "Chemie"),
    ("Energy (ATP)", "Energie (ATP)"),
    ("Health", "Gesundheit"),
    ("Growth", "Wachstum"),
    ("DNA copied", "DNA kopiert"),
    ("Voltage", "Spannung"),
    ("Water inside", "Wasser innen"),
    ("Peroxide", "Peroxid"),
    ("Fuel", "Brennstoff"),
    ("Sugar", "Zucker"),
    ("Starch", "Stärke"),
    ("Fat", "Fett"),
    ("Pyruvate", "Pyruvat"),
    ("Lactate", "Laktat"),
    ("Food", "Nahrung"),
    ("DNA to protein", "Von DNA zu Protein"),
    ("Nucleotides", "Nukleotide"),
    ("RNA", "RNA"),
    ("Amino acids", "Aminosäuren"),
    ("New proteins", "Neue Proteine"),
    ("Folded", "Gefaltet"),
    ("In vesicles", "In Vesikeln"),
    ("Salts and gases", "Salze und Gase"),
    ("Sodium", "Natrium"),
    ("Potassium", "Kalium"),
    ("Phosphate", "Phosphat"),
    ("Ammonium", "Ammonium"),
    ("Oxygen", "Sauerstoff"),
    ("CO\u{2082}", "CO\u{2082}"),
    // Organelles
    ("Cell membrane", "Zellmembran"),
    ("Cell wall", "Zellwand"),
    ("Nucleus", "Zellkern"),
    ("Nucleolus", "Kernkörperchen"),
    ("Ribosomes", "Ribosomen"),
    ("Rough ER", "Raues ER"),
    ("Smooth ER", "Glattes ER"),
    ("Golgi", "Golgi-Apparat"),
    ("Mitochondria", "Mitochondrien"),
    ("Chloroplasts", "Chloroplasten"),
    ("Lysosomes", "Lysosomen"),
    ("Peroxisomes", "Peroxisomen"),
    ("Food vacuoles", "Nahrungsvakuolen"),
    ("Storage vacuole", "Speichervakuole"),
    ("Water pump", "Wasserpumpe"),
    ("Proteasomes", "Proteasomen"),
    ("Centrosome", "Zentrosom"),
    ("Microtubules", "Mikrotubuli"),
    ("Actin", "Aktin"),
    ("Tough filaments", "Zähe Filamente"),
    ("Flagella", "Geißeln"),
    ("Cilia", "Wimpern"),
    ("Eyespot", "Augenfleck"),
    ("Ion pumps", "Ionenpumpen"),
    ("Lets oxygen and water through, holds everything else in", "Lässt Sauerstoff und Wasser durch und hält alles andere drinnen"),
    ("Stiff shell that resists bursting and being swallowed", "Steife Hülle, die vor dem Platzen und Verschlucktwerden schützt"),
    ("Keeps the DNA safe and copies its genes into RNA", "Schützt die DNA und kopiert ihre Gene in RNA"),
    ("Makes new ribosomes, inside the nucleus", "Baut im Zellkern neue Ribosomen"),
    ("Read RNA and string amino acids into proteins", "Lesen RNA und reihen Aminosäuren zu Proteinen auf"),
    ("Folds new proteins into shape", "Faltet neue Proteine in ihre Form"),
    ("Turns sugar into the fats that membranes are made of", "Macht aus Zucker die Fette, aus denen Membranen bestehen"),
    ("Sorts proteins and packs them into vesicles", "Sortiert Proteine und verpackt sie in Vesikel"),
    ("Burn fuel with oxygen for most of the cell's energy", "Verbrennen Brennstoff mit Sauerstoff und liefern die meiste Energie der Zelle"),
    ("Turn light, water and carbon dioxide into sugar and oxygen", "Machen aus Licht, Wasser und Kohlendioxid Zucker und Sauerstoff"),
    ("Digest food and worn-out parts", "Verdauen Nahrung und verschlissene Teile"),
    ("Destroy harmful peroxide and break down fat", "Zerstören schädliches Peroxid und bauen Fett ab"),
    ("Wrap around swallowed food", "Umschließen verschluckte Nahrung"),
    ("Stores fat, starch and water for hard times", "Speichert Fett, Stärke und Wasser für schlechte Zeiten"),
    ("Contractile vacuole: squeezes out water that seeps in", "Pulsierende Vakuole: drückt eingesickertes Wasser hinaus"),
    ("Shred damaged proteins so they can be used again", "Zerlegen beschädigte Proteine, damit sie wiederverwendet werden können"),
    ("Builds the spindle that pulls the DNA copies apart", "Baut die Spindel, die die DNA-Kopien auseinanderzieht"),
    ("Tracks on which vesicles travel through the cell", "Schienen, auf denen Vesikel durch die Zelle reisen"),
    ("Thin fibres that move the skin and grip prey", "Dünne Fasern, die die Hülle bewegen und Beute festhalten"),
    ("Ropes that keep the cell from tearing", "Seile, die die Zelle vor dem Zerreißen schützen"),
    ("Long whips for fast swimming, at a high cost", "Lange Peitschen für schnelles Schwimmen, das viel Energie kostet"),
    ("Short hairs for turning and gentle swimming", "Kurze Härchen zum Drehen und sanften Schwimmen"),
    ("Senses where the light comes from", "Spürt, woher das Licht kommt"),
    ("Push sodium out and potassium in, which makes the voltage", "Drücken Natrium hinaus und Kalium herein, dadurch entsteht die Spannung"),
    // Screens
    ("New world", "Neue Welt"),
    ("Settings", "Einstellungen"),
    ("Generate", "Erzeugen"),
    ("Start", "Starten"),
    ("Previous", "Vorherige"),
    ("Life begins with", "Das Leben beginnt mit"),
    ("Made of", "Bestehend aus"),
    ("Room for", "Platz für"),
    ("Done", "Fertig"),
    ("{} cells", "{} Zellen"),
    ("1 cell", "1 Zelle"),
    ("Plants", "Pflanzen"),
    ("Grazers", "Weidegänger"),
    ("Hunters", "Jäger"),
    ("Simple cells", "Einfache Zellen"),
    ("{} species", "{} Arten"),
    ("1 species", "1 Art"),
    ("Tools", "Werkzeuge"),
    ("Or press the right mouse button anywhere", "Oder drücke irgendwo die rechte Maustaste"),
    ("Click to go there", "Klicke, um dorthin zu gehen"),
    ("died out", "ist ausgestorben"),
    ("is a new species", "ist eine neue Art"),
    ("A swallowed cell lived on inside its eater", "Eine verschluckte Zelle lebte in ihrem Fresser weiter"),
    ("The last living cell died", "Die letzte lebende Zelle starb"),
    ("Picture", "Bild"),
    ("Picture saved in {}", "Bild gespeichert in {}"),
    ("Hide menus", "Menüs ausblenden"),
    ("Press Tab to see the menus again", "Drücke Tab, um die Menüs wieder zu sehen"),
    ("Stop following", "Nicht mehr folgen"),
    ("Back in the world, the camera stays with this cell", "Zurück in der Welt bleibt die Kamera bei dieser Zelle"),
    ("How it decides", "Wie sie entscheidet"),
    ("Senses in, decisions out", "Sinne links, Taten rechts"),
    ("Swim", "Schwimmen"),
    ("Turn", "Drehen"),
    ("Eat", "Fressen"),
    ("Always on", "Immer an"),
    ("Light", "Licht"),
    ("Light to one side", "Licht seitlich"),
    ("Light ahead", "Licht voraus"),
    ("Food to one side", "Nahrung seitlich"),
    ("Food ahead", "Nahrung voraus"),
    ("Prey to one side", "Beute seitlich"),
    ("Prey ahead", "Beute voraus"),
    ("Enemy to one side", "Feind seitlich"),
    ("Enemy ahead", "Feind voraus"),
    ("Energy", "Energie"),
    ("Touch", "Berührung"),
    ("Food here", "Nahrung hier"),
    ("Inner clock", "Innere Uhr"),
    ("Chance", "Zufall"),
    ("Damaged proteins", "Defekte Proteine"),
    ("In the cell", "In der Zelle"),
    ("In the water", "Im Wasser"),
    ("History", "Geschichte"),
    ("Go back here", "Hierher zurück"),
    ("Return to now", "Zurück zu jetzt"),
    ("Language", "Sprache"),
    ("Alerts", "Meldungen"),
    ("Important ones", "Wichtige"),
    ("All", "Alle"),
    ("Off", "Aus"),
    ("Screen", "Bildschirm"),
    ("Full screen", "Vollbild"),
    ("Window", "Fenster"),
    ("Rename", "Umbenennen"),
    // Narrator
    ("A new sea. Nobody planned what will become of it.", "Ein neues Meer. Niemand hat geplant, was daraus wird."),
    ("One cell, alone in a whole sea. Everything begins with it.", "Eine Zelle, allein in einem ganzen Meer. Mit ihr beginnt alles."),
    ("This sea is {} old. Life goes on from where it stopped.", "Dieses Meer ist {} alt. Das Leben geht dort weiter, wo es stehen geblieben ist."),
    ("Nothing lives here any more. Only the water still moves.", "Hier lebt nichts mehr. Nur das Wasser bewegt sich noch."),
    ("The last cell is gone. The water keeps every atom of it.", "Die letzte Zelle ist fort. Das Wasser behält jedes ihrer Atome."),
    ("One cell swallowed another and did not digest it. Now the two live as one.", "Eine Zelle hat eine andere verschluckt und nicht verdaut. Nun leben die beiden als eine."),
    ("The last plant has died. There is nothing left to graze on.", "Die letzte Pflanze ist gestorben. Es gibt nichts mehr zu weiden."),
    ("The last grazer has died. The plants have the light to themselves.", "Der letzte Weidegänger ist gestorben. Die Pflanzen haben das Licht für sich allein."),
    ("The last hunter has died. The grazers have nothing left to fear.", "Der letzte Jäger ist gestorben. Die Weidegänger haben nichts mehr zu fürchten."),
    ("The last simple cell has died.", "Die letzte einfache Zelle ist gestorben."),
    ("{} has died out. At its height, this species had {} cells.", "{} ist ausgestorben. In ihrer besten Zeit hatte diese Art {} Zellen."),
    ("{} has parted from {}. Many small changes made it a species of its own.", "{} hat sich von {} getrennt. Viele kleine Veränderungen haben daraus eine eigene Art gemacht."),
    ("For the first time, more than {} cells live here.", "Zum ersten Mal leben hier mehr als {} Zellen."),
    ("Only {} plants are left. Now each one counts.", "Nur noch {} Pflanzen sind übrig. Jetzt zählt jede einzelne."),
    ("Only {} grazers are left. Now each one counts.", "Nur noch {} Weidegänger sind übrig. Jetzt zählt jeder einzelne."),
    ("Only {} hunters are left. Now each one counts.", "Nur noch {} Jäger sind übrig. Jetzt zählt jeder einzelne."),
    ("Only {} simple cells are left. Now each one counts.", "Nur noch {} einfache Zellen sind übrig. Jetzt zählt jede einzelne."),
    ("The plants are spreading. There are {} of them now.", "Die Pflanzen breiten sich aus. Es sind jetzt {}."),
    ("The grazers are doing well. There are {} of them now.", "Den Weidegängern geht es gut. Es sind jetzt {}."),
    ("The hunters are multiplying. There are {} of them now.", "Die Jäger vermehren sich. Es sind jetzt {}."),
    ("The simple cells are spreading. There are {} of them now.", "Die einfachen Zellen breiten sich aus. Es sind jetzt {}."),
    ("The plants are dwindling. {} are left.", "Die Pflanzen werden weniger. {} sind noch da."),
    ("The grazers are dwindling. {} are left.", "Die Weidegänger werden weniger. {} sind noch da."),
    ("The hunters are dwindling. {} are left.", "Die Jäger werden weniger. {} sind noch da."),
    ("The simple cells are dwindling. {} are left.", "Die einfachen Zellen werden weniger. {} sind noch da."),
    ("Food is scarce. {} cells rest in cysts and wait.", "Nahrung ist knapp. {} Zellen ruhen in Zysten und warten."),
    ("{} is everywhere. More than half of all cells belong to it.", "{} ist überall. Mehr als die Hälfte aller Zellen gehört zu dieser Art."),
    ("Lately, far more cells starve than get eaten.", "Zurzeit verhungern viel mehr Zellen, als gefressen werden."),
    ("Lately, far more cells get eaten than starve.", "Zurzeit werden viel mehr Zellen gefressen, als verhungern."),
    ("Every cell here decides for itself, with 128 links between its signals.", "Jede Zelle hier entscheidet selbst, mit 128 Verbindungen zwischen ihren Signalen."),
    ("Nothing here is lost. When a cell dies, its atoms feed others.", "Hier geht nichts verloren. Stirbt eine Zelle, ernähren ihre Atome andere."),
    ("There is no goal here. What lives on, lives on.", "Hier gibt es kein Ziel. Was weiterlebt, lebt weiter."),
    ("The light fades on its way down. In the depths, life waits for what sinks.", "Das Licht wird auf dem Weg nach unten schwächer. In der Tiefe wartet das Leben auf das, was herabsinkt."),
    ("Every division copies the genes. Now and then, one of them changes.", "Jede Teilung kopiert die Gene. Ab und zu verändert sich eines davon."),
    ("Hot vents on the seabed feed cells that need no light.", "Heiße Quellen am Meeresboden ernähren Zellen, die kein Licht brauchen."),
    ("It is dividing. In a moment there will be two of them.", "Sie teilt sich. Gleich werden es zwei sein."),
    ("It has wrapped itself in a cyst. It can wait like this for a long time.", "Sie hat sich in eine Zyste gehüllt. So kann sie lange warten."),
    ("This one is running out of energy. It must find food or light soon.", "Dieser Zelle geht die Energie aus. Sie muss bald Nahrung oder Licht finden."),
    ("It has swallowed something, and now it takes its meal apart.", "Sie hat etwas verschluckt und zerlegt nun ihre Mahlzeit."),
    ("Behind this cell stand {} generations. Every one of them lived long enough to divide.", "Hinter dieser Zelle stehen {} Generationen. Jede davon lebte lange genug, um sich zu teilen."),
    ("Windows has no voice for this language, so the narrator only writes.", "Windows hat keine Stimme für diese Sprache, darum schreibt der Erzähler nur."),
    // Hints
    ("Scroll to dive into the water. Scroll back to see the whole sea.", "Dreh am Mausrad, um ins Wasser einzutauchen. Dreh zurück, um das ganze Meer zu sehen."),
    ("Hold the left mouse button and drag to move around.", "Halte die linke Maustaste und zieh, um dich zu bewegen."),
    ("Click a cell to look inside it.", "Klick auf eine Zelle, um in sie hineinzusehen."),
    ("This cell is alive right now. The words at the top left show more of it, and Esc leads back to the sea.", "Diese Zelle lebt gerade jetzt. Die Wörter oben links zeigen mehr von ihr, und Esc führt zurück ins Meer."),
    ("Time runs here. Pick a faster speed, or pause.", "Hier läuft die Zeit. Wähl ein schnelleres Tempo oder mach Pause."),
    ("Press the right mouse button for your powers and tools.", "Drück die rechte Maustaste für deine Kräfte und Werkzeuge."),
    ("These layers are the history of your world. Click them to travel back in time.", "Diese Schichten sind die Geschichte deiner Welt. Klick darauf, um in der Zeit zurückzureisen."),
    ("That is all you need. This sea is yours now.", "Mehr brauchst du nicht. Dieses Meer gehört jetzt dir."),
    ("No more hints", "Keine Hinweise mehr"),
    ("You can turn the hints on again in the settings.", "In den Einstellungen kannst du die Hinweise wieder einschalten."),
    ("Hints", "Hinweise"),
    ("On", "An"),
    ("Narrator", "Erzähler"),
    ("Written", "Geschrieben"),
    ("Written and spoken", "Geschrieben und gesprochen"),
    ("Colors of life", "Farben des Lebens"),
    ("Each species its own", "Jede Art hat ihre eigene"),
    ("For red-green weakness", "Bei Rot-Grün-Schwäche"),
    ("For blue-yellow weakness", "Bei Blau-Gelb-Schwäche"),
    // Codes and files
    ("Type or paste a code", "Code tippen oder einfügen"),
    ("Enter a code", "Code eingeben"),
    ("Copy code", "Code kopieren"),
    ("{} is copied", "{} ist kopiert"),
    ("Here is the world of this code", "Hier ist die Welt zu diesem Code"),
    ("This code is not complete, or a letter is wrong", "Dieser Code ist nicht vollständig, oder ein Zeichen stimmt nicht"),
    ("The code of this world. Whoever types it gets the same sea with the same first cells. Click to copy", "Der Code dieser Welt. Wer ihn eingibt, bekommt dasselbe Meer mit denselben ersten Zellen. Klick zum Kopieren"),
    ("Whoever types this code gets the same sea with the same first cells", "Wer diesen Code eingibt, bekommt dasselbe Meer mit denselben ersten Zellen"),
    ("from a file", "aus einer Datei"),
    ("Save this cell as a small file, to share it", "Speichert diese Zelle als kleine Datei zum Weitergeben"),
    ("Saved as {}", "Gespeichert als {}"),
    ("Open the folder of shared cells", "Ordner für geteilte Zellen öffnen"),
    ("Put cell files from others in there, or drop them on the game. They appear in this list", "Leg Zelldateien von anderen dort hinein oder zieh sie auf das Spiel. Sie erscheinen in dieser Liste"),
    ("This is not a cell file of NexEvolution", "Das ist keine Zelldatei von NexEvolution"),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        app::cell::SENSES,
        map::{ABOUT, AREAS},
        species::{Kind, JOBS, ORGANELLES},
    };

    #[test]
    fn everything_has_a_german_text() {
        let known: HashMap<&str, &str> = WORDS.iter().copied().collect();
        assert_eq!(known.len(), WORDS.len(), "a text is in the table twice");
        for (en, de) in WORDS {
            assert_eq!(en.matches("{}").count(), de.matches("{}").count(), "{en}");
        }
        let code = concat!(
            include_str!("app.rs"),
            include_str!("app/cell.rs"),
            include_str!("app/desk.rs"),
            include_str!("app/goals.rs"),
            include_str!("app/menu.rs"),
            include_str!("challenge.rs"),
            include_str!("app/past.rs"),
            include_str!("app/powers.rs"),
            include_str!("app/story.rs"),
            include_str!("app/watch.rs"),
            include_str!("narrator.rs"),
            include_str!("lang.rs"),
        );
        // This file holds the table itself, which does not count as a use.
        let table = code.find("const WORDS").unwrap();
        let code = &code[..table];
        let mut wanted: Vec<&str> = Vec::new();
        // Texts marked in the code, also when the call is split over lines.
        for start in ["tr(", "fill("] {
            for part in code.split(start).skip(1) {
                if let Some(t) = part.trim_start().strip_prefix('"') {
                    wanted.push(&t[..t.find('"').unwrap()]);
                }
            }
        }
        assert!(wanted.len() > 40, "only {} texts found", wanted.len());
        wanted.extend(ORGANELLES.iter().chain(&JOBS).chain(&AREAS).chain(&ABOUT));
        wanted.extend(Kind::ALL.map(Kind::name));
        wanted.extend(SENSES);
        wanted.extend(crate::challenge::ALL.iter().flat_map(|c| [c.name, c.about]));
        wanted.extend(crate::app::watch::MAPS);
        for t in wanted {
            assert!(known.contains_key(t), "no German for: {t}");
        }
        // And nothing in the table is left over from older versions.
        for (en, _) in WORDS {
            let shown = en.replace('\u{2082}', "\\u{2082}");
            let there = code.contains(&format!("\"{shown}\"")) || ORGANELLES.contains(en) || JOBS.contains(en) || AREAS.contains(en) || ABOUT.contains(en) || Kind::ALL.iter().any(|k| k.name() == *en) || crate::app::watch::MAPS.contains(en);
            assert!(there, "no longer used: {en}");
        }
    }
}

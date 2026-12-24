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
    // Time bar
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
    // Field book
    ("Field book", "Feldbuch"),
    ("Every species, who eats whom, and the lives you followed", "Jede Art, wer wen frisst, und die Leben, denen du gefolgt bist"),
    ("Species", "Arten"),
    ("Food web", "Nahrungsnetz"),
    ("Life stories", "Lebensgeschichten"),
    ("Alive", "Lebend"),
    ("Died out", "Ausgestorben"),
    ("Nobody has died out yet.", "Noch ist niemand ausgestorben."),
    ("Nobody is alive.", "Niemand lebt."),
    ("Where it lives", "Wo sie lebt"),
    ("Near the surface", "Nahe der Oberfläche"),
    ("In the middle water", "Im mittleren Wasser"),
    ("In the deep", "In der Tiefe"),
    ("Top speed", "Höchsttempo"),
    ("Armor", "Panzerung"),
    ("Generation", "Generation"),
    ("Appeared", "Entstanden"),
    ("Most at once", "Höchstzahl"),
    ("Born", "Geboren"),
    ("Came from", "Stammt ab von"),
    ("the first cells", "den ersten Zellen"),
    ("Why it died out", "Warum sie ausstarb"),
    ("From its best time with {} it took {}.", "Seit ihrer besten Zeit mit {} dauerte es {}."),
    ("Eats", "Frisst"),
    ("Eaten by", "Wird gefressen von"),
    ("chemicals from hot vents", "Stoffe aus heißen Quellen"),
    ("light, and what drifts in the water", "Licht und was im Wasser treibt"),
    ("How its cells die", "Wie ihre Zellen sterben"),
    ("Changed since its ancestor", "Seit dem Vorfahren verändert"),
    ("Visit one", "Eine besuchen"),
    ("Another species has this name already", "So heißt schon eine andere Art"),
    ("Way of life", "Lebensweise"),
    ("Eaten", "Gefressen"),
    ("Starved", "Verhungert"),
    ("Old age", "Altersschwäche"),
    ("Poisoned", "Vergiftet"),
    ("Burst", "Geplatzt"),
    ("Removed by you", "Von dir entfernt"),
    ("Worn down in the crowd", "Im Gedränge aufgerieben"),
    ("Other causes", "Andere Ursachen"),
    ("{} of its last cells were swallowed, most of them by {}.", "{} ihrer letzten Zellen wurden verschluckt, die meisten von {}."),
    ("{} of its last cells were swallowed.", "{} ihrer letzten Zellen wurden verschluckt."),
    ("It starved because its prey had run low: only {} was left.", "Sie verhungerte, weil ihre Beute knapp wurde: Nur {} war noch übrig."),
    ("It starved. Others took the light and food around it.", "Sie verhungerte. Andere nahmen ihr Licht und Nahrung."),
    ("It starved. It caught too little prey.", "Sie verhungerte. Sie fing zu wenig Beute."),
    ("Its cells grew old and had too few children.", "Ihre Zellen wurden alt und hatten zu wenige Nachkommen."),
    ("Peroxide, a waste product of breathing, poisoned it.", "Peroxid, ein Abfallstoff der Atmung, hat sie vergiftet."),
    ("Its cells burst because too much water seeped in.", "Ihre Zellen platzten, weil zu viel Wasser eindrang."),
    ("You removed its last cells.", "Du hast ihre letzten Zellen entfernt."),
    ("The sea was too full, and waste and touch wore it down.", "Das Meer war zu voll, und Abfall und Berührung rieben sie auf."),
    ("Many things came together.", "Vieles kam zusammen."),
    ("Its descendant {} took its place.", "Ihr Nachkomme {} nahm ihren Platz ein."),
    ("Swallowed {} cells of {}", "Verschluckte {} Zellen von {}"),
    ("Swallowed a cell of {}", "Verschluckte eine Zelle von {}"),
    ("Divided {} times", "Teilte sich {}-mal"),
    ("Divided and lived on as one of the daughters", "Teilte sich und lebte als eine der Töchter weiter"),
    ("Got away from an enemy {} times", "Entkam {}-mal einem Feind"),
    ("Got away from an enemy", "Entkam einem Feind"),
    ("Went hungry and rested in a cyst", "Hungerte und ruhte in einer Zyste"),
    ("Woke up from its cyst", "Erwachte aus ihrer Zyste"),
    ("You healed it", "Du hast sie geheilt"),
    ("You changed its genes", "Du hast ihre Gene verändert"),
    ("A swallowed cell of {} lived on inside it", "Eine verschluckte Zelle von {} lebte in ihr weiter"),
    ("Was swallowed by {}", "Wurde verschluckt von {}"),
    ("Died of old age", "Starb an Altersschwäche"),
    ("Died of peroxide in its body", "Starb am Peroxid in ihrem Körper"),
    ("Burst because too much water seeped in", "Platzte, weil zu viel Wasser eindrang"),
    ("You removed it", "Du hast sie entfernt"),
    ("Died", "Gestorben"),
    ("Dots flow from the eaten to their eaters. The larger they are, the more was eaten lately.", "Punkte fließen von den Gefressenen zu ihren Fressern. Je größer sie sind, desto mehr wurde zuletzt gefressen."),
    ("Smaller species left out: {}", "Kleinere Arten, die hier fehlen: {}"),
    ("Nobody has eaten anybody since this world was opened.", "Seit diese Welt geöffnet wurde, hat noch niemand jemanden gefressen."),
    ("Click a cell, and its story begins: what it eats, whom it escapes, its children and how it dies.", "Klicke eine Zelle an, und ihre Geschichte beginnt: was sie frisst, wem sie entkommt, ihre Kinder und wie sie stirbt."),
    ("died", "gestorben"),
    ("marked", "markiert"),
    ("alive", "lebt"),
    ("Generation {}, {}", "Generation {}, {}"),
    ("Its species", "Ihre Art"),
    ("Go to it", "Zu ihr gehen"),
    ("Divided {}×, swallowed {}, got away {}×", "{}× geteilt, {} verschluckt, {}× entkommen"),
    ("You first looked at it", "Du hast sie zum ersten Mal angesehen"),
    ("and {} more moments", "und {} weitere Momente"),
    ("Story", "Geschichte"),
    ("Its species in the field book", "Ihre Art im Feldbuch"),
    ("The mark is gone", "Die Markierung ist weg"),
    ("There is room for {} marks. Right-click one to remove it.", "Es ist Platz für {} Markierungen. Ein Rechtsklick entfernt eine."),
    ("This cell is marked", "Diese Zelle ist markiert"),
    ("This place is marked", "Dieser Ort ist markiert"),
    ("Place", "Ort"),
    ("Right-click removes it", "Rechtsklick entfernt sie"),
    ("Mark this place, or the chosen cell, to find it again (B)", "Markiere diesen Ort oder die gewählte Zelle, um sie wiederzufinden (B)"),
    ("Mark", "Markieren"),
    ("Keep it at hand: marked cells wait at the right side of the world", "Behalte sie griffbereit: Markierte Zellen warten am rechten Rand der Welt"),
    // Camera
    ("Living light", "Lebendes Licht"),
    ("Stained", "Gefärbt"),
    ("Dark field", "Dunkelfeld"),
    ("X-ray", "Röntgen"),
    ("This cell has died", "Diese Zelle ist gestorben"),
    ("Now there are two", "Jetzt sind es zwei"),
    ("It senses prey and swims toward it", "Sie spürt Beute und schwimmt auf sie zu"),
    ("It is dividing. Soon there will be two.", "Sie teilt sich. Bald sind es zwei."),
    ("An enemy is near, and it tries to get away", "Ein Feind ist nah, und sie versucht zu entkommen"),
    ("The last one of its kind", "Die Letzte ihrer Art"),
    ("One of only {} of its kind", "Eine von nur {} ihrer Art"),
    ("The largest cell of this world", "Die größte Zelle dieser Welt"),
    ("The fastest cell of this world", "Die schnellste Zelle dieser Welt"),
    ("It has swallowed {}, more than anyone else alive", "Sie hat {} verschluckt, mehr als alle anderen, die leben"),
    ("The oldest cell of this world: {} old", "Die älteste Zelle dieser Welt: {} alt"),
    ("It went hungry, and rests in a cyst until food comes", "Sie hungerte und ruht in einer Zyste, bis Nahrung kommt"),
    ("Looking for something worth filming", "Die Kamera sucht etwas Sehenswertes"),
    ("Stop (Esc)", "Beenden (Esc)"),
    ("Film saved in {}", "Film gespeichert in {}"),
    ("The film could not be saved: {}", "Der Film ließ sich nicht speichern: {}"),
    ("Time-lapse {} of {}", "Zeitraffer {} von {}"),
    ("Film {} of {}", "Film {} von {}"),
    ("Stop", "Stopp"),
    ("Camera", "Kamera"),
    ("Documentary, films, pictures and microscopes", "Dokumentarfilm, Videos, Bilder und Mikroskope"),
    ("Documentary", "Dokumentarfilm"),
    ("The camera finds hunts, births and rare cells by itself", "Die Kamera findet Jagden, Geburten und seltene Zellen von selbst"),
    ("Start (C)", "Starten (C)"),
    ("Film", "Film"),
    ("Saves a video of what you see, without the menus, up to a minute long", "Speichert ein Video von dem, was du siehst, ohne die Menüs, bis zu einer Minute lang"),
    ("Film (R)", "Filmen (R)"),
    ("Picture (P)", "Bild (P)"),
    ("Time-lapse", "Zeitraffer"),
    ("The world runs in turbo, and one minute of video shows this much of its time:", "Die Welt läuft im Turbo, und eine Minute Video zeigt so viel von ihrer Zeit:"),
    ("1 hour", "1 Stunde"),
    ("{} hours", "{} Stunden"),
    ("Microscope (L)", "Mikroskop (L)"),
    // What is known about real organelles
    ("Real cell membranes are two molecules thick. Stacked, ten thousand of them would be as thick as a sheet of paper.", "Echte Zellmembranen sind zwei Moleküle dick. Zehntausend davon übereinander wären so dick wie ein Blatt Papier."),
    ("Plants build theirs from cellulose, the stuff of wood, cotton and paper. Most bacteria have one too.", "Pflanzen bauen ihre aus Zellulose, dem Stoff in Holz, Baumwolle und Papier. Auch die meisten Bakterien haben eine."),
    ("Stretched out, the DNA in the nucleus of one human cell would be about two meters long.", "Ausgestreckt wäre die DNA im Kern einer einzigen menschlichen Zelle etwa zwei Meter lang."),
    ("It has no skin of its own. It is simply the busiest place in the nucleus.", "Es hat keine eigene Hülle. Es ist einfach die belebteste Stelle im Zellkern."),
    ("Every living thing on Earth has them, so our last common ancestor must have had them too.", "Jedes Lebewesen der Erde hat sie, also muss sie schon unser letzter gemeinsamer Vorfahre gehabt haben."),
    ("It looks rough under the microscope because it is studded with ribosomes.", "Unter dem Mikroskop sieht es rau aus, weil es mit Ribosomen besetzt ist."),
    ("In your liver, it also breaks down poisons such as alcohol.", "In deiner Leber baut es auch Gifte wie Alkohol ab."),
    ("Named after Camillo Golgi, who found it in 1898. Many thought it was only a flaw of his method.", "Benannt nach Camillo Golgi, der ihn 1898 entdeckte. Viele hielten ihn nur für einen Fehler seiner Methode."),
    ("They were once free bacteria that a larger cell swallowed. They still have their own DNA.", "Sie waren einst freie Bakterien, die eine größere Zelle verschluckte. Sie haben noch immer eigene DNA."),
    ("They come from swallowed cyanobacteria. The two together make nearly all the oxygen we breathe.", "Sie stammen von verschluckten Cyanobakterien ab. Beide zusammen erzeugen fast den ganzen Sauerstoff, den wir atmen."),
    ("Inside they are about as sour as coffee or tomatoes, and only there do their enzymes work well.", "Innen sind sie etwa so sauer wie Kaffee oder Tomaten, und nur dort arbeiten ihre Enzyme richtig."),
    ("Fireflies glow with an enzyme that sits in their peroxisomes.", "Glühwürmchen leuchten mit einem Enzym, das in ihren Peroxisomen sitzt."),
    ("An amoeba flows around its prey and closes its skin behind it. White blood cells catch bacteria the same way.", "Eine Amöbe fließt um ihre Beute und schließt die Hülle dahinter. Weiße Blutkörperchen fangen Bakterien genauso."),
    ("In a grown plant cell it can fill nine tenths of the space. When it runs empty, the plant wilts.", "In einer ausgewachsenen Pflanzenzelle kann sie neun Zehntel des Raums füllen. Ist sie leer, welkt die Pflanze."),
    ("A Paramecium in fresh water empties its pumps every few seconds. Without them it would burst.", "Ein Pantoffeltierchen im Süßwasser leert seine Pumpen alle paar Sekunden. Ohne sie würde es platzen."),
    ("Cells mark old proteins with a small tag, ubiquitin. Finding that out won a Nobel Prize in 2004.", "Zellen markieren alte Proteine mit einem kleinen Anhänger, Ubiquitin. Diese Entdeckung bekam 2004 einen Nobelpreis."),
    ("Animal cells have one, but most plants divide well without it.", "Tierzellen haben eines, aber die meisten Pflanzen teilen sich gut ohne."),
    ("Motor proteins walk along them step by step and carry their load behind them.", "Motorproteine laufen Schritt für Schritt auf ihnen entlang und ziehen ihre Last hinter sich her."),
    ("The same protein moves your muscles.", "Dasselbe Protein bewegt deine Muskeln."),
    ("Your hair and nails are made of filaments of this family.", "Deine Haare und Nägel bestehen aus Filamenten dieser Familie."),
    ("Sperm cells swim with one. Those of bacteria are built quite differently and spin like a propeller.", "Spermien schwimmen mit einer. Die Geißeln von Bakterien sind ganz anders gebaut und drehen sich wie ein Propeller."),
    ("Your airways are lined with them. They sweep dust and germs up and out.", "Deine Atemwege sind damit ausgekleidet. Sie fegen Staub und Keime nach oben hinaus."),
    ("Green algae such as Chlamydomonas have one. Eyes in animals began with simple light spots, too.", "Grünalgen wie Chlamydomonas haben einen. Auch die Augen der Tiere begannen mit einfachen Lichtflecken."),
    ("They use about a fifth of all the energy your body needs at rest.", "Sie verbrauchen etwa ein Fünftel der Energie, die dein Körper in Ruhe benötigt."),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        app::cell::SENSES,
        map::{ABOUT, AREAS},
        species::{Kind, JOBS, LESSONS, ORGANELLES},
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
            include_str!("app/book.rs"),
            include_str!("app/camera.rs"),
            include_str!("app/cell.rs"),
            include_str!("app/marks.rs"),
            include_str!("app/menu.rs"),
            include_str!("app/past.rs"),
            include_str!("app/powers.rs"),
            include_str!("app/watch.rs"),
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
        wanted.extend(ORGANELLES.iter().chain(&JOBS).chain(&LESSONS).chain(&AREAS).chain(&ABOUT));
        wanted.extend(Kind::ALL.map(Kind::name));
        wanted.extend(SENSES);
        for t in wanted {
            assert!(known.contains_key(t), "no German for: {t}");
        }
        // And nothing in the table is left over from older versions.
        for (en, _) in WORDS {
            let shown = en.replace('\u{2082}', "\\u{2082}");
            let there = code.contains(&format!("\"{shown}\"")) || ORGANELLES.contains(en) || JOBS.contains(en) || LESSONS.contains(en) || AREAS.contains(en) || ABOUT.contains(en) || Kind::ALL.iter().any(|k| k.name() == *en);
            assert!(there, "no longer used: {en}");
        }
    }
}

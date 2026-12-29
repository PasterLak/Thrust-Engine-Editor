use super::{Language, find};
use std::collections::HashMap;
use std::sync::LazyLock;
use thrust_play_build::blocks::{Block, Kind, Slot, Type};

const BLOCKS: &[(&str, &str)] = &[
    ("when_start", "wenn das Spiel beginnt"),
    ("when_key", "wenn Taste % % wird"),
    ("when_clicked", "wenn ich % werde"),
    ("when_touch", "wenn ich % berühre"),
    ("when_apart", "wenn ich % nicht mehr berühre"),
    ("when_hear", "wenn ich % höre"),
    ("when_true", "wenn % wahr wird"),
    ("when_step", "in jedem Schritt des Spiels"),
    ("when_copied", "wenn ich als Kopie beginne"),
    ("send", "sage allen %"),
    ("forward", "gehe % vorwärts"),
    ("turn_right", "drehe dich % Grad nach rechts"),
    ("turn_left", "drehe dich % Grad nach links"),
    ("face", "zeige auf %"),
    ("set_direction", "zeige in Richtung %"),
    ("turn_around", "drehe dich % Grad %"),
    ("turn_slowly", "drehe dich % Grad % in % Sekunden"),
    ("spin", "drehe dich ständig % Grad pro Sekunde %"),
    ("set_turn", "setze meine Drehung % auf % Grad"),
    ("turn_to", "drehe dich auf x % y % z %"),
    ("turn_towards", "drehe dich zu % um höchstens % Grad"),
    ("look_at", "schaue auf %, auch hoch und runter"),
    ("go", "gehe zu x % y %"),
    ("go_to", "gehe zu %"),
    ("glide", "gleite in % Sekunden zu x % y %"),
    ("change_x", "ändere x um %"),
    ("change_y", "ändere y um %"),
    ("change_z", "ändere z um %"),
    ("set_x", "setze x auf %"),
    ("set_y", "setze y auf %"),
    ("set_z", "setze z auf %"),
    ("walk", "gehe mit den Tasten, Tempo %"),
    ("run_jump", "laufe und springe mit den Tasten, Tempo % Sprung %"),
    ("walk_to", "gehe um Hindernisse herum zu %"),
    ("stop_walking", "bleibe stehen"),
    ("arrived", "bin ich angekommen?"),
    ("follow", "folge % mit Tempo %"),
    ("trail", "gleite sanft zu %, % Sekunden"),
    ("bounce", "pralle vom Rand ab"),
    ("stay", "bleibe im Bild"),
    ("x", "mein x"),
    ("y", "mein y"),
    ("z", "mein z"),
    ("direction", "meine Richtung"),
    ("turned", "meine Drehung %"),
    ("way_to", "Richtung zu %"),
    ("push", "stoße mich um x % y %"),
    ("set_speed", "setze mein Tempo auf x % y %"),
    ("spin_body", "drehe meinen Körper % Grad pro Sekunde %"),
    ("jump", "springe mit Tempo %"),
    ("freeze", "falle und bewege dich nicht mehr"),
    ("release", "falle und bewege dich wieder"),
    ("grounded", "bin ich am Boden?"),
    ("speed_x", "mein Tempo x"),
    ("speed_y", "mein Tempo y"),
    ("say_for", "sage % für % Sekunden"),
    ("say", "sage %"),
    ("act", "spiele die Bewegung %"),
    ("act_once", "spiele die Bewegung % einmal"),
    ("act_over", "spiele zusätzlich die Bewegung %"),
    ("acted", "ist meine Bewegung zu Ende?"),
    ("write", "schreibe %"),
    ("color", "setze die Farbe auf %"),
    ("figure", "werde zu: %"),
    ("picture", "setze das Bild auf %"),
    ("next_frame", "nächstes Einzelbild"),
    ("frame", "zeige Einzelbild %"),
    ("animate", "spiele Einzelbilder % bis %, % pro Sekunde"),
    ("look_side", "schaue nach %"),
    ("grow", "wachse um % Prozent"),
    ("set_size", "setze die Größe auf %"),
    ("show", "zeige dich"),
    ("hide", "verstecke dich"),
    ("ghost", "werde % Prozent durchsichtig"),
    ("layer", "gehe auf Ebene %"),
    ("burst", "zerplatze in % Funken"),
    ("sparks", "sprühe % Funken pro Sekunde"),
    ("start_track", "starte meine Animation"),
    ("stop_track", "stoppe meine Animation"),
    ("zoom", "Kamera: zeige % Einheiten Höhe"),
    ("size", "meine Größe"),
    ("set_value", "setze meinen Balken auf %"),
    ("value", "mein Balken"),
    ("words", "mein Text"),
    ("open_menu", "öffne Menü %"),
    ("close_menu", "schließe Menü %"),
    ("play_sound", "spiele Klang %"),
    ("stop_sound", "stoppe meinen Klang"),
    ("volume", "setze die Lautstärke auf % Prozent"),
    ("start_film", "spiele meinen Film von Anfang an"),
    ("stop_film", "stoppe meinen Film"),
    ("film_to", "spiele meinen Film ab % Sekunden"),
    ("film_time", "Sekunden meines Films"),
    ("tune", "setze % des Spiels auf % Prozent"),
    ("wait", "warte % Sekunden"),
    ("repeat", "wiederhole % Mal"),
    ("forever", "wiederhole für immer"),
    ("if", "falls %"),
    ("if_else", "falls %"),
    ("wait_until", "warte, bis %"),
    ("repeat_until", "wiederhole, bis %"),
    ("at_once", "auf einmal, % Mal"),
    ("stop", "beende diesen Stapel"),
    ("copy_me", "mache eine Kopie von mir"),
    ("copy", "mache eine Kopie von %"),
    ("make", "erschaffe hier das Prefab %"),
    ("make_at", "erschaffe das Prefab % bei x % y % z %"),
    ("game_speed", "lass die Zeit mit % Prozent laufen"),
    ("shake_pad", "rüttle das Gamepad mit % Prozent für % Sekunden"),
    ("shake_camera", "schüttle die Kamera um % für % Sekunden"),
    ("remember_text", "merke den Text % als %"),
    ("recall_text", "gemerkter Text %"),
    ("thing_ahead", "was vor mir ist, bis % weit"),
    ("free_ahead", "freier Weg vor mir, höchstens %"),
    ("remove", "entferne mich"),
    ("scene", "gehe zur Szene %"),
    ("load_scene_with", "lade die Szene % mit % = %"),
    ("scene_data", "was als % mitkam"),
    ("restart", "beginne die Szene neu"),
    ("save_game", "speichere das Spiel als %"),
    ("load_game", "lade das Spiel %"),
    ("remember", "merke % als %"),
    ("quit", "beende das Spiel"),
    ("touching", "berühre ich %?"),
    ("key_down", "wird Taste % %?"),
    ("talking", "ist ein Gespräch offen?"),
    ("mouse_on", "werde ich %?"),
    ("keys_way", "Lauftasten: % von -1 bis 1"),
    ("distance", "Abstand zu %"),
    ("sees", "sehe ich % bis % weit im Winkel von %?"),
    ("has_save", "gibt es den Spielstand %?"),
    ("recall", "gemerkt als %"),
    ("count", "Anzahl von %"),
    ("mouse_x", "Maus x"),
    ("mouse_y", "Maus y"),
    ("time", "Sekunden seit dem Start"),
    ("delta", "Sekunden eines Schritts"),
    ("log", "notiere % in den Ereignissen"),
    ("add", "% + %"),
    ("subtract", "% - %"),
    ("multiply", "% × %"),
    ("divide", "% ÷ %"),
    ("remainder", "Rest von % ÷ %"),
    ("limit", "% zwischen % und % gehalten"),
    ("mix", "zwischen % und %, Anteil %"),
    ("closer", "von % näher an % um %"),
    ("random", "Zufallszahl von % bis %"),
    ("function", "% von %"),
    ("less", "% < %"),
    ("same", "% = %"),
    ("more", "% > %"),
    ("compare", "% % %"),
    ("within", "% liegt zwischen % und %"),
    ("and", "% und %"),
    ("or", "% oder %"),
    ("either", "entweder % oder %, nicht beides"),
    ("not", "nicht %"),
    ("join", "verbinde % %"),
    ("letters", "Anzahl der Buchstaben in %"),
    ("letter", "Buchstabe % von %"),
    ("set", "setze % auf %"),
    ("change", "ändere % um %"),
    ("variable", "%"),
    ("list_add", "füge % hinzu zu %"),
    ("list_remove", "entferne Nummer % aus %"),
    ("list_replace", "ersetze Nummer % in % durch %"),
    ("list_clear", "leere %"),
    ("list_item", "Nummer % aus %"),
    ("list_count", "Länge von %"),
    ("value_at", "Wert von %"),
    ("is_on", "ist % an?"),
    ("put_value", "ändere % zu %"),
    ("heard", "habe ich gerade % gehört?"),
    ("speed_z", "meine Geschwindigkeit z"),
    ("push_deep", "stoße mich um z %"),
    ("body_near", "Nummer des nächsten losen Dings bis % weit"),
    ("body_ahead", "Nummer des losen Dings vor mir bis % weit"),
    ("pull_ahead", "halte Ding Nummer % vor mir, % entfernt"),
    ("throw_ahead", "wirf Ding Nummer % nach vorn mit Tempo %"),
    ("act_loop", "spiele zusätzlich dauernd die Bewegung %"),
    ("list_facts", "fülle % mit allen, die passen: %"),
    ("way", "fülle % mit dem Weg in % von % nach %"),
    ("way_cost", "Kosten des Weges in % von % nach %"),
    ("next_on_way", "nächster Ort in % von % nach %"),
    (
        "reach",
        "fülle % mit allem, was in % von % aus höchstens % kostet",
    ),
    ("link", "verbinde in % von % nach % mit Kosten %"),
    ("unlink", "trenne in % von % nach %"),
    ("doing", "was ich gerade tue"),
    ("smaller", "das Kleinere von % und %"),
    ("larger", "das Größere von % und %"),
    ("list_has", "% enthält %?"),
    ("is_true", "ist es wahr: %?"),
    ("know", "ab jetzt ist wahr: %"),
    ("forget", "nicht mehr wahr ist: %"),
    ("change_fact", "ändere den letzten Wert: %"),
    ("find_fact", "wer passt: %"),
    ("nearest_fact", "das Nächste, das passt: %"),
    ("count_facts", "wie viele passen: %"),
    ("why", "warum ist es wahr: %"),
    ("think", "denke wie %"),
    ("is_doing", "tue ich gerade %?"),
    ("deed_word", "Wort % von dem, was ich tue"),
    ("deed_done", "was ich tue, ist geschafft"),
    ("deed_failed", "was ich tue, ist misslungen"),
    ("grow_map", "Karte wie % mit % Spalten, % Zeilen, Nummer %"),
    ("tell", "erzähle % und warte, bis es gelesen ist"),
    ("ask_two", "lass den Spieler wählen: % oder %"),
    ("ask_three", "lass den Spieler wählen: % oder % oder %"),
    ("define", "mein Block % mit %"),
    ("do", "führe % aus"),
    ("given", "%"),
    ("lua", "Lua: %"),
    ("lua_number", "Lua-Zahl %"),
    ("lua_text", "Lua-Text %"),
    ("lua_flag", "Lua ja oder nein %"),
    ("lua_file", "Lua für das ganze Skript: %"),
    ("back", "beende meinen Block"),
];

const NAMES: &[(&str, &str)] = &[
    ("else", "sonst"),
    ("the second answer", "die zweite Antwort"),
    ("the third answer", "die dritte Antwort"),
    ("do", "tue"),
    ("value", "Wert"),
    ("choose", "wählen"),
    ("yes?", "ja?"),
    ("+ inputs", "+ Eingaben"),
    ("variable", "Variable"),
    ("number", "Zahl"),
    ("text", "Text"),
    ("yes or no", "ja oder nein"),
    ("list", "Liste"),
];

const PICKS: &[(&str, &str)] = &[
    ("pressed", "gedrückt"),
    ("released", "losgelassen"),
    ("held down", "gehalten"),
    ("not held", "nicht gehalten"),
    ("clicked", "angeklickt"),
    ("clicked with the right button", "rechts angeklickt"),
    ("pointed at", "mit der Maus berührt"),
    ("left by the mouse", "von der Maus verlassen"),
    ("around y", "um y"),
    ("around x", "um x"),
    ("around z", "um z"),
    ("sideways", "seitwärts"),
    ("forwards", "vorwärts"),
    ("square root", "Quadratwurzel"),
    ("sine", "Sinus"),
    ("cosine", "Kosinus"),
    ("round", "gerundet"),
    ("round down", "abgerundet"),
    ("round up", "aufgerundet"),
    ("without sign", "ohne Vorzeichen"),
    ("square", "Quadrat"),
    ("circle", "Kreis"),
    ("triangle", "Dreieck"),
    ("rounded square", "rundes Quadrat"),
    ("volume", "die Lautstärke"),
    ("music", "die Musik"),
    ("effects", "die Effekte"),
    ("right", "rechts"),
    ("left", "links"),
];

const KEYS: &[(&str, &str)] = &[
    ("space", "Leertaste"),
    ("up", "Pfeil hoch"),
    ("down", "Pfeil runter"),
    ("left", "Pfeil links"),
    ("right", "Pfeil rechts"),
    ("enter", "Enter"),
    ("shift", "Umschalt"),
    ("mouse", "Maus"),
    ("right mouse", "rechte Maus"),
    ("any key", "beliebige Taste"),
    ("Backspace", "Rücktaste"),
    ("Left Alt", "Alt links"),
    ("Right Alt", "Alt rechts"),
    ("Page Up", "Bild auf"),
    ("Page Down", "Bild ab"),
    ("Delete", "Entf"),
    ("Insert", "Einfg"),
    ("Home", "Pos1"),
    ("End", "Ende"),
];

const PLACES: &[(&str, &str)] = &[("mouse", "Maus"), ("edge", "Rand")];
const ANSWERS: &[(&str, &str)] = &[("yes", "ja"), ("no", "nein")];

static KNOWN: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| BLOCKS.iter().copied().collect());

fn among(rows: &'static [(&str, &str)], text: &str) -> Option<&'static str> {
    let row = rows.iter().find(|(english, _)| *english == text);
    row.map(|(_, german)| *german)
}

fn in_german(slot: Slot, text: &str) -> Option<&'static str> {
    match slot {
        Slot::Pick(choices) if choices.first() == Some(&"space") => {
            among(KEYS, text).or_else(|| find(Language::German, &format!("key.{text}")))
        }
        Slot::Pick(_) => among(PICKS, text),
        Slot::Thing(_) => among(PLACES, text),
        Slot::Flag => among(ANSWERS, text),
        _ => None,
    }
}

pub fn name(language: Language, text: &str) -> &str {
    let german = || among(NAMES, text).filter(|_| language == Language::German);
    german().unwrap_or(text)
}

pub fn choice(language: Language, slot: Slot, text: &str) -> &str {
    let german = || in_german(slot, text).filter(|_| language == Language::German);
    german().unwrap_or(text)
}

pub fn kind(language: Language, kind: Type) -> &'static str {
    let text = match kind {
        Type::Number => "number",
        Type::Text => "text",
        Type::Flag => "yes or no",
        Type::List => "list",
    };
    name(language, text)
}

pub fn words(language: Language, kind: &Kind) -> &str {
    let german = || KNOWN.get(kind.id).copied();
    let german = (language == Language::German).then(german).flatten();
    german.unwrap_or(kind.words)
}

pub fn piece(language: Language, block: &Block, index: usize) -> &str {
    let own = block.is.slots.len();
    let named = index
        .checked_sub(own)
        .is_some_and(|index| index < block.names.len());
    if named || language != Language::German {
        return block.piece(index);
    }
    let words = words(language, block.is).split('%');
    words.into_iter().nth(index.min(own)).unwrap_or_default().trim()
}

pub fn title(language: Language, kind: &Kind) -> String {
    let words = words(language, kind).split('%').map(str::trim);
    let words: Vec<_> = words.filter(|word| !word.is_empty()).collect();
    if words.is_empty() {
        name(language, "variable").to_owned()
    } else {
        words.join(" … ")
    }
}

pub fn fits(language: Language, kind: &Kind, wanted: &str) -> bool {
    let wanted = wanted.to_lowercase();
    let own = |language| title(language, kind).to_lowercase().contains(&wanted);
    own(language) || own(Language::English)
}

#[cfg(test)]
mod tests {
    use super::*;
    use thrust_play_build::blocks::{Form, KINDS};

    #[test]
    fn every_block_and_every_choice_speaks_german() {
        assert_eq!(BLOCKS.len(), KINDS.len());
        for kind in KINDS {
            let own = KNOWN.get(kind.id).unwrap_or_else(|| panic!("{}", kind.id));
            assert_eq!(own.matches('%').count(), kind.slots.len(), "{}", kind.id);
            if let Form::Wrap(arms) = kind.form {
                let named = arms.iter().filter(|arm| !arm.is_empty());
                assert!(named.into_iter().all(|arm| among(NAMES, arm).is_some()));
            }
            for slot in kind.slots {
                let Slot::Pick(choices) = slot else { continue };
                let words = choices.iter().filter(|text| text.chars().count() > 1);
                if choices.first() != Some(&"space") {
                    for text in words {
                        assert!(in_german(*slot, text).is_some(), "{text}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_key_and_a_side_are_not_the_same_word() {
        let of = |id: &str, text: &'static str| {
            let kind = KINDS.iter().find(|kind| kind.id == id).unwrap();
            choice(Language::German, kind.slots[0], text)
        };
        assert_eq!(of("when_key", "left"), "Pfeil links");
        assert_eq!(of("look_side", "left"), "links");
        assert_eq!(of("when_key", "Left Shift"), "Umschalt links");
        assert_eq!(of("when_key", "Dash"), "Dash");
        assert_eq!(of("touching", "edge"), "Rand");
    }

    #[test]
    fn a_block_is_found_by_its_german_and_its_english_words() {
        let jump = KINDS.iter().find(|kind| kind.id == "jump").unwrap();
        assert!(fits(Language::German, jump, "Spring") && fits(Language::German, jump, "jump"));
        assert!(!fits(Language::Russian, jump, "spring"));
        assert_eq!(title(Language::Russian, jump), "jump with speed");
    }
}

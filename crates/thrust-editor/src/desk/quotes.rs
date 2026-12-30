use super::think::{Offer, Word};
use super::{Desk, guess};
use crate::mentions::{self, Quote};
use crate::tongue::Tongue;
use std::collections::BTreeSet;
use thrust_play_build::script::thrust::known;

const SOUNDS: &[&str] = &["wav", "ogg", "mp3", "flac"];
const PICTURES: &[&str] = &["png", "jpg", "jpeg", "webp", "bmp", "tga"];
const MODELS: &[&str] = &["gltf", "glb"];
const EVENTS: &[&str] = &[
    "start", "copied", "click", "touch", "apart", "key", "mouse", "hear", "changes",
];
const TUNES: &[&str] = &["Volume", "Music", "Sounds"];
const AXES: &[&str] = &["x", "y", "z"];

#[derive(Default)]
pub struct Shelf {
    pub actions: Vec<(String, String)>,
    pub scenes: Vec<String>,
    pub prefabs: Vec<String>,
    pub materials: Vec<String>,
    pub assets: Vec<String>,
    pub things: Vec<(String, Vec<String>)>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) enum Want {
    Message,
    Action,
    Key,
    Scene,
    Prefab,
    Thing,
    Menu,
    File(&'static [&'static str]),
    Path,
    One(&'static [&'static str]),
    Same(String),
}

pub(super) fn wanted(tongue: Tongue, quote: &Quote) -> Option<Want> {
    let call = if tongue == Tongue::Sharp {
        thrust_play::rules::snake(quote.call)
    } else {
        quote.call.to_owned()
    };
    let first = quote.place == 0;
    let label = quote.label;
    Some(match call.as_str() {
        "when" if tongue == Tongue::Thrust => return None,
        "when" if first => Want::One(EVENTS),
        "when" if quote.place == 1 => match quote.first {
            "hear" => Want::Message,
            "key" => Want::Key,
            "mouse" => Want::One(&known::MOUSE),
            "touch" | "apart" => Want::Thing,
            _ => return None,
        },
        "when" if quote.first == "key" => Want::One(&known::KEYS),
        "hear" | "heard" if first => Want::Message,
        "send" | "send_with" if first && label != "to" => Want::Message,
        "send_to" if quote.place == 1 => Want::Message,
        "send" | "send_to" => Want::Thing,
        "key" if first => Want::Key,
        "key" => Want::One(&known::KEYS),
        "holds" | "pressed" | "released" if first => Want::Key,
        "does" | "did" | "held" if first && tongue != Tongue::Thrust => Want::Action,
        "mouse" | "mouse_on" => Want::One(&known::MOUSE),
        "load_scene" | "load_scene_with" | "load_scene_one" | "go_to_scene" if first => Want::Scene,
        "make" | "make_at" if first => Want::Prefab,
        "play_sound" => Want::File(SOUNDS),
        "set_picture" => Want::File(PICTURES),
        "open_menu" | "close_menu" => Want::Menu,
        "tune" if first => Want::One(TUNES),
        "rotate" | "set_turn" | "rotation_of" | "spin_body" | "turn_slowly" => Want::One(AXES),
        "get" | "is_on" | "get_number" | "changes" => Want::Path,
        "set" if first => Want::Path,
        "set" if quote.first.ends_with("Look.model") => Want::File(MODELS),
        "set" if quote.first.ends_with("Sound.file") => Want::File(SOUNDS),
        "set" if quote.first.contains("exture") || quote.first.ends_with("picture") => Want::File(PICTURES),
        "touch" | "apart" | "thing" | "nearest" | "all" | "copy" | "touches" | "distance_to" | "sees"
        | "count_of" | "go_to" | "face" | "follow" | "walk_to" | "trail" | "look_at" | "turn_towards"
        | "way_to" => Want::Thing,
        "tell" if quote.place == 1 || label == "who" => Want::Thing,
        _ if quote.compared == "other" => Want::Thing,
        _ if quote.compared == "message" => Want::Message,
        _ if !quote.compared.is_empty() => Want::Same(quote.compared.to_owned()),
        _ => return None,
    })
}

pub fn names_thing(tongue: Tongue, quote: &Quote) -> bool {
    matches!(wanted(tongue, quote), Some(Want::Thing | Want::Menu))
}

fn words(all: impl IntoIterator<Item = String>) -> Vec<Word> {
    let all = all.into_iter().filter(|name| !name.is_empty());
    all.map(|name| Word::made(&name, "", 0)).collect()
}

fn ends(file: &str, kinds: &[&str]) -> bool {
    let end = file.rsplit_once('.').map(|(_, end)| end.to_lowercase());
    end.is_some_and(|end| kinds.contains(&end.as_str()))
}

impl Desk {
    fn quote_here(&self) -> Option<(Want, [usize; 2])> {
        let page = self.pages.get(self.shown)?;
        let tongue = Tongue::of(&page.path);
        if page.text.caret != page.text.mark {
            return None;
        }
        let line = page.text.line_of(page.text.caret);
        let start = page.text.start(line);
        let quote = mentions::quote(tongue, page.text.line(line), page.text.caret - start)?;
        let want = wanted(tongue, &quote)?;
        Some((want, quote.range.map(|at| at + start)))
    }

    fn path_words(&self, before: &str) -> Vec<Word> {
        let Some(shelf) = &self.shelf else {
            return Vec::new();
        };
        let bridges = &self.thoughts.deeds.bridges;
        let owner = before
            .trim_end_matches('.')
            .rsplit('.')
            .next()
            .unwrap_or_default();
        if owner.is_empty() {
            let parts: BTreeSet<_> = bridges.parts().collect();
            let mut all = words(shelf.things.iter().map(|(name, _)| name.clone()));
            all.extend(words(parts.into_iter().map(str::to_owned)));
            return all;
        }
        let fields = bridges.fields(owner);
        if !fields.is_empty() {
            return words(fields);
        }
        let thing = shelf.things.iter().filter(|(name, _)| name == owner);
        words(thing.flat_map(|(_, parts)| parts.iter().cloned()))
    }

    fn quoted_words(&self, want: &Want, before: &str) -> Vec<Word> {
        let said = |name: &str| {
            let all = self.thoughts.deeds.said.get(name).into_iter().flatten();
            words(all.cloned())
        };
        let Some(shelf) = &self.shelf else {
            return Vec::new();
        };
        let actions = || shelf.actions.iter().map(|(name, keys)| Word::made(name, keys, 0));
        let ordered = |own: Vec<Word>, order: &str| {
            own.into_iter()
                .map(move |word| Word {
                    order: order.to_owned(),
                    ..word
                })
                .collect::<Vec<_>>()
        };
        match want {
            Want::Message => said(mentions::MESSAGES),
            Want::Action => actions().collect(),
            Want::Key => {
                let mut all = ordered(actions().collect(), "0");
                let keys = ["any key"]
                    .iter()
                    .chain(&thrust_play::KEYS)
                    .chain(&thrust_play::PADS);
                all.extend(ordered(words(keys.map(|key| (*key).to_owned())), "1"));
                all
            }
            Want::Scene => words(shelf.scenes.iter().cloned()),
            Want::Prefab => words(shelf.prefabs.iter().cloned()),
            Want::Thing => words(
                shelf
                    .things
                    .iter()
                    .map(|(name, _)| name.clone())
                    .chain(shelf.prefabs.iter().cloned()),
            ),
            Want::Menu => {
                let menus = shelf.things.iter();
                let menus = menus.filter(|(_, parts)| parts.iter().any(|part| part == "Menu"));
                words(menus.map(|(name, _)| name.clone()))
            }
            Want::File(kinds) => words(shelf.assets.iter().filter(|file| ends(file, kinds)).cloned()),
            Want::Path => self.path_words(before),
            Want::One(all) => words(all.iter().map(|name| (*name).to_owned())),
            Want::Same(name) if name.contains("aterial") => words(shelf.materials.iter().cloned()),
            Want::Same(name) => said(name),
        }
    }

    pub(super) fn offer_quoted(&mut self) -> bool {
        let Some((want, [from, mut to])) = self.quote_here() else {
            return false;
        };
        (self.offer, self.wants_shelf) = (None, true);
        let Some(page) = self.pages.get(self.shown) else {
            return true;
        };
        let (text, caret) = (&page.text.text, page.text.caret);
        let typed = &text[from..caret];
        let start = match want {
            Want::Path => from + typed.rfind('.').map_or(0, |at| at + 1),
            _ => from,
        };
        if want == Want::Path {
            to = caret + text[caret..to].find('.').unwrap_or(to - caret);
        }
        let pool = self.quoted_words(&want, &text[from..start]);
        let offer = guess::offer(pool, &text[start..caret], &self.thought.habits);
        self.offer = offer.map(|offer| Offer {
            range: Some([start, to]),
            ..offer
        });
        true
    }

    pub fn take_wish(&mut self) -> bool {
        std::mem::take(&mut self.wants_shelf)
    }

    pub fn give_shelf(&mut self, shelf: Shelf) {
        self.shelf = Some(shelf);
        if self.offer.is_none() {
            self.offer_quoted();
            self.wants_shelf = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(tongue: Tongue, line: &str) -> Option<Want> {
        let caret = line.find('|').unwrap();
        let line = line.replace('|', "");
        wanted(tongue, &mentions::quote(tongue, &line, caret)?)
    }

    #[test]
    fn a_text_knows_what_it_names() {
        let thrust = |line: &str| at(Tongue::Thrust, line);
        assert_eq!(thrust("when hear(\"|\") { }"), Some(Want::Message));
        assert_eq!(thrust("when hear(\"|"), Some(Want::Message));
        assert_eq!(thrust("if pressed(\"Gr|\") { }"), Some(Want::Key));
        assert_eq!(
            thrust("when key(\"E\", \"|\") { }"),
            Some(Want::One(&known::KEYS))
        );
        assert_eq!(thrust("send(\"hit\", to: \"|\")"), Some(Want::Thing));
        assert_eq!(thrust("load_scene(\"ma|in\")"), Some(Want::Scene));
        assert_eq!(thrust("set(\"Look.model\", \"|\")"), Some(Want::File(MODELS)));
        assert_eq!(thrust("a = get(\"Door.|\")"), Some(Want::Path));
        assert_eq!(thrust("if stage = \"|\" { }"), Some(Want::Same("stage".into())));
        assert_eq!(thrust("say(\"he|llo\")"), None);
        assert_eq!(thrust("say(\"a\") // hear(\"|\")"), None);
        assert_eq!(
            at(Tongue::Lua, "self:when(\"hear\", '|', function(self)"),
            Some(Want::Message)
        );
        assert_eq!(at(Tongue::Sharp, "me.LoadScene(\"|\");"), Some(Want::Scene));
        assert_eq!(at(Tongue::Rust, "if controls.did(\"|\") {"), Some(Want::Action));
    }
    #[test]
    fn messages_and_actions_are_offered_in_quotes() {
        let root = std::env::temp_dir().join(format!("thrust-quotes-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("ear.thrust");
        std::fs::write(&path, "when hear(\"\")\nif pressed(\"ju\")\n").unwrap();
        let mut desk = Desk::new(&root, true, 13.0);
        desk.open(&path, 1).unwrap();
        mentions::said(
            Tongue::Thrust,
            "send(\"ring loudly\")",
            &mut desk.thoughts.deeds.said,
        );
        let names = |desk: &Desk| {
            let words = desk.offer.iter().flat_map(|offer| &offer.words);
            words.map(|word| word.text.clone()).collect::<Vec<_>>()
        };
        desk.pages[0].text.place(11, false);
        desk.offer();
        assert!(desk.take_wish());
        let actions = vec![("Jump".to_owned(), "Space".to_owned())];
        desk.give_shelf(Shelf {
            actions,
            ..Shelf::default()
        });
        assert_eq!(names(&desk), ["ring loudly"]);
        assert!(desk.accept(1.0) && desk.pages[0].text.text.starts_with("when hear(\"ring loudly\")"));
        let caret = desk.pages[0].text.text.find("ju").unwrap() + 2;
        desk.pages[0].text.place(caret, false);
        desk.offer();
        assert_eq!(names(&desk)[0], "Jump");
        std::fs::remove_dir_all(&root).unwrap();
    }
}

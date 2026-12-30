use super::text::{Text, is_word};
use super::think::{Call, FUNCTIONS, Offer, Word};
use super::{Desk, guess};
use crate::checks::deeds::Common;
use crate::tongue::Tongue;
use std::collections::HashSet;
use thrust_play_build::commands;
use thrust_play_build::script::thrust::base;
use thrust_play_build::script::thrust::known::{self, Command};

const OPENED: [(&str, &str); 10] = [
    ("changes", "when changes(health) { }"),
    ("start", "when start { }"),
    ("copied", "when copied { }"),
    ("touch", "when touch(\"Player\") { }"),
    ("apart", "when apart(\"Player\") { }"),
    ("key", "when key(\"space\") { }"),
    ("click", "when click { }"),
    ("mouse", "when mouse(\"pointed at\") { }"),
    ("hear", "when hear(\"go\") { }"),
    ("step", "every step { }"),
];
const OF_LISTS: [&str; 4] = ["add", "remove", "remove_at", "clear"];

fn of_command(command: &Command) -> Word {
    Word::made(command.name, &command.shown(), FUNCTIONS[0])
}

fn found(name: &str, tongue: Tongue) -> Option<&'static Command> {
    match tongue {
        Tongue::Thrust => known::find(name).or_else(|| known::OF_VALUES.get(name)),
        Tongue::Lua => known::commands().find(|command| command.lua == name),
        Tongue::Sharp => {
            let own = commands::of_sharp().iter().any(|(known, _)| *known == name);
            known::commands().find(|command| own && commands::pascal(command.name) == name)
        }
        _ => None,
    }
}

pub(super) fn hinted(word: &str, tongue: Tongue) -> Word {
    let own = commands::of_sharp().iter().find(|(name, _)| *name == word);
    let shown = match tongue {
        Tongue::Sharp => own.map(|(_, shown)| (*shown).to_owned()),
        Tongue::Lua => found(word, tongue).map(|command| as_called(word, command)),
        _ => None,
    };
    match shown {
        Some(shown) => Word::made(word, &shown, FUNCTIONS[0]),
        None => Word::made(word, "", 0),
    }
}

fn as_called(name: &str, command: &Command) -> String {
    let shown = command.shown();
    format!("{name}{}", &shown[command.name.len()..])
}

fn plain_line(text: &Text) -> &str {
    let start = text.start(text.line_of(text.caret));
    &text.text[start..text.caret]
}

pub fn in_text(line: &str) -> bool {
    let (mut inside, mut skip, mut depth) = (false, false, 0_u32);
    let mut before = ' ';
    for letter in line.chars() {
        match letter {
            _ if skip => skip = false,
            '\\' if inside => skip = true,
            '{' if inside => depth += 1,
            '}' if inside => depth = depth.saturating_sub(1),
            '"' if depth == 0 => inside = !inside,
            '/' if !inside && before == '/' => return true,
            _ => {}
        }
        before = letter;
    }
    inside && depth == 0
}

pub fn is_double(text: &Text) -> bool {
    let line = plain_line(text);
    let signs = ["==", "!=", "<=", ">=", "+=", "-=", "*=", "/="];
    let single = line.ends_with('=') && !signs.iter().any(|sign| line.ends_with(sign));
    text.caret == text.mark && single && !in_text(line)
}

pub fn offer(text: &Text, commons: &[Common], habits: &[String]) -> Option<Offer> {
    let line = plain_line(text);
    let from = line
        .rfind(|letter| !is_word(letter))
        .map_or(0, |at| at + line[at..].chars().next().map_or(1, char::len_utf8));
    let (before, start) = line.split_at(from);
    if in_text(line) || start.starts_with(|letter: char| letter.is_ascii_digit()) {
        return None;
    }
    let mut all: Vec<Word> = Vec::new();
    if before.trim() == "when" || before.trim() == "every" {
        let own = OPENED
            .iter()
            .filter(|(_, shown)| shown.starts_with(before.trim()));
        all.extend(own.map(|(name, shown)| Word::made(name, shown, 0)));
    }
    if before.trim_start() == "extends " {
        all.extend(base::parts().map(|name| Word::made(name, "", 0)));
        return sorted(all, &text.text, start, habits);
    }
    let owner = before.strip_suffix('.').unwrap_or_default();
    let owner = owner.rsplit(|letter| !is_word(letter)).next().unwrap_or_default();
    let mut shared = commons.iter().filter(|own| own.owner == owner).peekable();
    if shared.peek().is_some() {
        all.extend(shared.map(|own| Word::made(&own.name, &own.label, FUNCTIONS[0])));
    } else if before.ends_with('.') && base::fields_of(owner).next().is_some() {
        all.extend(base::fields_of(owner).map(|name| Word::made(name, owner, 0)));
    } else if owner == "message" {
        return guess::offer(all, start, habits);
    } else if before.ends_with('.') {
        let lists = OF_LISTS.iter().filter_map(|name| known::OF_VALUES.get(name));
        all.extend(lists.map(of_command));
        all.push(Word::made("count", "", 0));
        all.extend(known::OF_THINGS.values().map(of_command));
        all.extend(known::PROPERTIES.iter().map(|(name, ..)| Word::made(name, "", 0)));
    } else if start.is_empty() {
        return guess::offer(all, start, habits);
    } else {
        let [from, to] = text.word_at(text.caret);
        let around = [&text.text[..from], &text.text[to..]];
        let near = around
            .into_iter()
            .flat_map(|part| part.split(|letter| !is_word(letter)));
        let near = near.filter(|word| known::find(word).is_none() && word.chars().count() > 1);
        all.extend(near.map(|word| Word::made(word, "", 0)));
        let extended = text.text.lines().find_map(|line| line.strip_prefix("extends "));
        let extended = extended.unwrap_or_default().trim();
        all.extend(base::fields_of(extended).map(|name| Word::made(name, extended, 0)));
        if before.trim() != "every" {
            all.extend(known::commands().map(of_command));
            all.extend(known::PROPERTIES.iter().map(|(name, ..)| Word::made(name, "", 0)));
            all.extend(Tongue::Thrust.keys().iter().map(|word| Word::made(word, "", 0)));
        }
    }
    sorted(all, &text.text, start, habits)
}

fn sorted(all: Vec<Word>, whole: &str, start: &str, habits: &[String]) -> Option<Offer> {
    let used: HashSet<_> = whole.split(|letter| !is_word(letter)).collect();
    let all = all.into_iter().map(|mut word| {
        word.order = if used.contains(word.text.as_str()) {
            "0"
        } else {
            "1"
        }
        .to_owned();
        word
    });
    guess::offer(all, start, habits)
}

pub fn call(text: &Text, tongue: Tongue) -> Option<Call> {
    let line = plain_line(text);
    let (mut open, mut inside, mut skip) = (Vec::new(), false, false);
    for (at, letter) in line.char_indices() {
        match letter {
            _ if skip => skip = false,
            '\\' if inside => skip = true,
            '"' => inside = !inside,
            '(' | '[' if !inside => open.push((letter, at, 0)),
            ')' | ']' if !inside => {
                open.pop();
            }
            ',' if !inside => {
                if let Some((.., count)) = open.last_mut() {
                    *count += 1;
                }
            }
            _ => {}
        }
    }
    let (_, at, count) = open.pop().filter(|(sign, ..)| *sign == '(')?;
    let name = line[..at].rsplit(|letter| !is_word(letter)).next()?;
    let command = found(name, tongue)?;
    if command.inputs.is_empty() {
        return None;
    }
    let label = as_called(name, command);
    let given = line[at + 1..].rsplit(',').next().unwrap_or_default();
    let named = given.split_once(':').map(|(name, _)| name.trim());
    let named = named.and_then(|name| command.inputs.iter().position(|input| input.name == name));
    let mut from = name.len() + 1;
    let mut part = None;
    for (index, input) in command.inputs.iter().enumerate() {
        let to = from + input.name.len() + usize::from(!input.needed);
        if index == named.unwrap_or(count) {
            part = Some([from, to]);
        }
        from = to + 2;
    }
    Some(Call { label, part })
}

impl Desk {
    pub(super) fn is_told(&self) -> bool {
        let page = self.pages.get(self.shown);
        page.is_some_and(|page| Tongue::of(&page.path) == Tongue::Thrust)
    }

    pub(super) fn offer_told(&mut self) {
        let Some(page) = self.pages.get(self.shown) else {
            return;
        };
        let commons = &self.thoughts.deeds.commons;
        self.offer = offer(&page.text, commons, &self.thought.habits);
        self.thought.call = call(&page.text, Tongue::Thrust);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at_end(line: &str) -> Text {
        let mut text = Text::new(line.to_owned());
        text.place(line.len(), false);
        text
    }

    fn words(text: &Text, commons: &[Common]) -> Vec<Word> {
        offer(text, commons, &[])
            .map(|offer| offer.words)
            .unwrap_or_default()
    }

    fn names(line: &str) -> Vec<String> {
        words(&at_end(line), &[])
            .into_iter()
            .map(|word| word.text)
            .collect()
    }

    #[test]
    fn shared_functions_are_offered_behind_their_file() {
        let commons = crate::checks::deeds::commons(
            "scripts/life/land.thrust",
            "shared function near(a, b) { return a }\nfunction own() { }\n",
        );
        let found = words(&at_end("x = Land.ne"), &commons);
        assert_eq!((found.len(), &found[0].detail[..]), (1, "near(a, b)"));
        for (file, text) in [
            (
                "scripts/own_way.rs",
                "pub fn near_to(me: &mut Me, far: f32) -> f32 { far }\n",
            ),
            (
                "scripts/OwnWay.cs",
                "public static class A { [Shared] public static float NearTo(Me me, float far) => far; }",
            ),
        ] {
            let found = words(
                &at_end("x = OwnWay.ne"),
                &crate::checks::deeds::commons(file, text),
            );
            assert_eq!((found.len(), &found[0].detail[..]), (1, "near_to(far)"), "{file}");
        }
        assert!(names("when ch").contains(&"changes".to_owned()));
    }

    #[test]
    fn the_editor_and_the_game_know_the_same_values_of_components() {
        let built = thrust_play_build::engine_fields();
        for (part, fields) in thrust_play::engine_fields() {
            let told = built.get(&part).map(|own| format!("{own:?}"));
            assert_eq!(told, Some(format!("{fields:?}")), "{part}");
        }
    }

    #[test]
    fn a_component_and_its_values_are_offered_to_who_extends_it() {
        assert!(names("extends Joi").contains(&"Joint".to_owned()));
        assert!(names("extends Body\nwhen start { mas").contains(&"mass".to_owned()));
        assert!(!names("when start { mas").contains(&"mass".to_owned()));
        assert!(names("Body.mas").contains(&"mass".to_owned()));
    }

    #[test]
    fn commands_events_and_own_names_are_offered() {
        assert!(names("gli").contains(&"glide".to_owned()));
        assert_eq!(names("when tou"), ["touch", "touches"]);
        assert!(names("when ").contains(&"start".to_owned()));
        assert_eq!(names("every s"), ["step"]);
        assert!(names("bag.a").contains(&"add".to_owned()));
        assert!(names("shield = 1\nshi").contains(&"shield".to_owned()));
        assert_eq!(names("say(\"gli"), Vec::<String>::new());
        assert_eq!(names("// gli"), Vec::<String>::new());
        assert!(names("say(\"{gli").contains(&"glide".to_owned()));
        let glide = words(&at_end("glid"), &[]).remove(0);
        assert_eq!(glide.detail, "glide(seconds, x, y)");
    }

    #[test]
    fn the_value_that_is_written_now_is_shown() {
        let part = |line: &str| {
            let call = call(&at_end(line), Tongue::Thrust)?;
            let [from, to] = call.part?;
            Some(call.label[from..to].to_owned())
        };
        assert_eq!(part("glide(").as_deref(), Some("seconds"));
        assert_eq!(part("glide(1, random(1, 2), ").as_deref(), Some("y"));
        assert_eq!(part("glide(x: 5, seconds: ").as_deref(), Some("seconds"));
        assert_eq!(part("say(\"a, b (\", ").as_deref(), Some("seconds?"));
        assert_eq!(part("say(\"a\")"), None);
        assert_eq!(part("bag[1, "), None);
    }

    #[test]
    fn lua_and_sharp_see_the_same_hints() {
        let label = |line: &str, tongue| call(&at_end(line), tongue).map(|call| call.label);
        let next = "me.NextOnWay(\"road\", ";
        let shown = label(next, Tongue::Sharp);
        assert_eq!(shown.as_deref(), Some("NextOnWay(graph, from, to)"));
        let shown = label("self:is_true(", Tongue::Lua);
        assert_eq!(shown.as_deref(), Some("is_true(fact)"));
        assert!(label("self:nothing(", Tongue::Lua).is_none() && label("me.Vec(", Tongue::Sharp).is_none());
        let detail = |word: &str, tongue| hinted(word, tongue).detail;
        assert!(detail("NearestFact", Tongue::Sharp).starts_with("NearestFact(string fact)"));
        assert_eq!(detail("way_cost", Tongue::Lua), "way_cost(graph, from, to)");
        for (tongue, word) in [
            (Tongue::Sharp, "WayCost"),
            (Tongue::Lua, "common"),
            (Tongue::Lua, "nearest"),
            (Tongue::Rust, "nearest_fact"),
        ] {
            assert!(tongue.common().contains(&word), "{word}");
        }
    }

    #[test]
    fn a_second_equals_sign_is_not_written() {
        let double = |line: &str| is_double(&at_end(line));
        assert!(double("if a =") && double("a="));
        assert!(!double("if a !=") && !double("say(\"a =") && !double("a +=") && !double("if a "));
    }
}

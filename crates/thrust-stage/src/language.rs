use std::borrow::Cow;
use std::path::Path;
use thrust_core::EventLog;
use thrust_ecs::World;
use thrust_play::language::{choose, file, offers, open};
use thrust_play::places::Places;
use thrust_play::{Answers, Language, Phrasebook};

fn picked(language: &Language, wishes: &[String]) -> String {
    if !language.now.is_empty() {
        return language.now.clone();
    }
    let known: Vec<_> = language.offers.iter().map(String::as_str).collect();
    let known: Vec<_> = known.into_iter().chain([language.own.as_str()]).collect();
    choose(wishes, &known).unwrap_or(&language.own).to_owned()
}

fn load(world: &mut World, root: &Path, wishes: &[String]) {
    let assets = Places::of(root).home("assets");
    let Some(mut language) = world.resource_mut::<Language>() else {
        return;
    };
    language.offers = offers(&assets);
    let (asked, name) = (language.now.clone(), picked(&language, wishes));
    let translated = file(&assets, &name).is_file();
    let foreign = name != language.own;
    let (mut book, problems) = match open(&assets, &name) {
        Ok(found) => found,
        Err(_) if !translated && !foreign => (Phrasebook::default(), Vec::new()),
        Err(error) => (Phrasebook::default(), vec![error.to_string()]),
    };
    if let Some(mut log) = world.resource_mut::<EventLog>() {
        for problem in problems {
            log.push("game.language", format!("{name}: {problem}"));
        }
    }
    book.asked = Some(asked);
    world.insert_resource(book);
}

pub fn begin(world: &mut World, root: &Path) {
    let wishes = if cfg!(feature = "live") {
        Vec::new()
    } else {
        thrust_platform::languages()
    };
    load(world, root, &wishes);
}

pub fn follow(world: &mut World, root: &Path) {
    let asked = world.resource::<Language>().map(|language| &language.now);
    let known = world
        .resource::<Phrasebook>()
        .and_then(|book| book.asked.as_ref());
    if asked != known {
        begin(world, root);
    }
}

pub fn spoken<'a>(world: &'a World, words: &'a str) -> Cow<'a, str> {
    let answers = world.resource::<Answers>();
    let words = match world.resource::<Phrasebook>().filter(|book| !book.is_empty()) {
        Some(book) => book.of(words, |name| answers?.of(name)?.parse().ok()),
        None => Cow::Borrowed(words),
    };
    match answers.filter(|_| words.contains('{')) {
        Some(answers) => Cow::Owned(answers.fill(&words)),
        None => words,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_game_speaks_the_language_of_the_player() {
        let root = std::env::temp_dir().join(format!("thrust-language-{}", std::process::id()));
        std::fs::create_dir_all(root.join("assets/languages")).unwrap();
        std::fs::write(
            root.join("assets/languages/ru.txt"),
            "Start = Начать\n{coins} coins = {coins} монета | {coins} монеты | {coins} монет",
        )
        .unwrap();
        let mut world = World::default();
        thrust_play::begin(&mut world).unwrap();
        load(&mut world, &root, &["ru-RU".into(), "en".into()]);
        assert_eq!(spoken(&world, "Start"), "Начать");
        world.insert_resource(Answers {
            names: vec!["coins".into()],
            words: vec!["3".into()],
        });
        assert_eq!(spoken(&world, "{coins} coins"), "3 монеты");
        world.resource_mut::<Language>().unwrap().now = "en".into();
        follow(&mut world, &root);
        assert_eq!(spoken(&world, "Start"), "Start");
        assert_eq!(spoken(&world, "{coins} coins"), "3 coins");
        world.resource_mut::<Language>().unwrap().now = "de".into();
        follow(&mut world, &root);
        assert_eq!(
            world.resource::<EventLog>().map_or(0, |log| log.since(0).count()),
            1
        );
        std::fs::remove_dir_all(&root).unwrap();
    }
}

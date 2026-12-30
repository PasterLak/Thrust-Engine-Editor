use super::*;
use std::time::Duration;

struct Place {
    root: PathBuf,
    home: PathBuf,
    scene: PathBuf,
    page: PathBuf,
}

impl Place {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("thrust-journal-{name}-{}", std::process::id()));
        for folder in ["scenes", "scripts"] {
            std::fs::create_dir_all(root.join(folder)).unwrap();
        }
        let own = Self {
            home: root.join("home"),
            scene: root.join("scenes/main.scene.json"),
            page: root.join("scripts/a.lua"),
            root,
        };
        std::fs::write(&own.scene, scene("old").to_string()).unwrap();
        std::fs::write(&own.page, "one\r\n").unwrap();
        own
    }

    fn open(&self) -> Journal {
        let mut journal = Journal::inside(self.home.clone(), &self.root);
        while !journal.ready {
            let news = journal.news.recv().unwrap();
            assert_eq!(journal.hear(news), None);
        }
        journal
    }

    fn draft(&self) -> Draft {
        let mut state = State::read(&scene("new")).unwrap();
        state.materials =
            std::sync::Arc::new(json!({ "Gold": { "metal": 1.0 } }).as_object().unwrap().clone());
        Draft {
            scene: Some(("main".into(), self.scene.clone(), state)),
            pages: vec![(self.page.clone(), "two\n".into())],
        }
    }

    fn later(path: &Path) {
        let file = File::options().append(true).open(path).unwrap();
        file.set_modified(SystemTime::now() + Duration::from_mins(1))
            .unwrap();
    }
}

fn scene(name: &str) -> Value {
    json!({ "version": 1, "world": {}, "things": [{ "id": 1, "parts": { "Name": { "text": name } } }] })
}

#[test]
fn unsaved_work_is_written_in_time_and_found_after_a_crash() {
    let place = Place::new("crash");
    let mut journal = place.open();
    assert!(journal.found().is_none());
    assert!(!journal.is_due(10.0, Some(1)));
    assert!(journal.is_due(12.5, Some(1)));
    journal.write(place.draft());
    assert!(!journal.is_due(20.0, Some(1)));
    assert!(journal.is_written());
    drop(journal);
    let mut journal = place.open();
    assert!(!journal.is_due(90.0, Some(1)));
    let kept = journal.take().unwrap();
    let (name, state) = kept.scene.unwrap();
    assert_eq!((name.as_str(), state.things[0].name()), ("main", "new"));
    assert_eq!(kept.materials["Gold"]["metal"], 1.0);
    assert_eq!(kept.pages, [(place.page.clone(), "two\n".to_owned())]);
    assert!(!journal.is_due(91.0, None));
    drop(journal);
    assert!(place.open().found().is_none());
    std::fs::remove_dir_all(place.root).unwrap();
}

#[test]
fn a_normal_end_leaves_nothing_and_a_failed_one_leaves_the_work() {
    let place = Place::new("end");
    place.open().finish(Some(place.draft()));
    let mut journal = place.open();
    assert!(journal.found().is_some());
    journal.finish(None);
    drop(journal);
    let mut journal = place.open();
    assert!(journal.found().is_some());
    journal.forget();
    drop(journal);
    let mut journal = place.open();
    assert!(journal.found().is_none());
    assert!(!journal.is_due(1.0, Some(1)));
    assert!(journal.is_due(9.0, Some(1)));
    journal.write(place.draft());
    journal.finish(None);
    drop(journal);
    assert!(place.open().found().is_none());
    std::fs::remove_dir_all(place.root).unwrap();
}

#[test]
fn files_that_are_newer_or_the_same_are_not_offered() {
    let place = Place::new("newer");
    place.open().finish(Some(place.draft()));
    Place::later(&place.scene);
    std::fs::write(&place.page, "two\r\n").unwrap();
    let journal = place.open();
    let kept = journal.found().unwrap();
    assert!(kept.scene.is_none() && kept.pages.is_empty() && kept.materials.len() == 1);
    drop(journal);
    std::fs::create_dir_all(place.root.join("materials")).unwrap();
    std::fs::write(place.root.join("materials/Gold.json"), "{\"metal\": 1.0}").unwrap();
    assert!(place.open().found().is_none());
    assert_eq!(std::fs::read_dir(place.home.join("old")).unwrap().count(), 1);
    std::fs::remove_dir_all(place.root).unwrap();
}

#[test]
fn a_second_editor_does_not_take_the_journal_of_the_first() {
    let place = Place::new("two");
    let mut first = place.open();
    assert!(!first.is_due(1.0, Some(1)));
    assert!(first.is_due(9.0, Some(1)));
    first.write(place.draft());
    let mut second = place.open();
    assert!(second.found().is_none());
    second.finish(None);
    drop(second);
    drop(first);
    assert!(place.open().found().is_some());
    std::fs::remove_dir_all(place.root).unwrap();
}

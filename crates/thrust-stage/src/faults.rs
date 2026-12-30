use crate::session::Session;
use thrust_core::{Error, EventLog, QuickSet, Result};

const MOST: usize = 64;
const GRAVE: [&str; 2] = ["script.runtime", "ecs.other_world"];

#[derive(Default)]
pub(crate) struct Faults {
    forgiving: bool,
    told: QuickSet<String>,
}

fn script_of(text: &str) -> &str {
    let place = text.split_once(": ").map_or(text, |(place, _)| place);
    let line = place.rsplit_once(':');
    line.filter(|(_, line)| line.parse::<u32>().is_ok())
        .map_or(place, |(script, _)| script)
}

impl Faults {
    fn is_news(&mut self, error: &Error) -> bool {
        let script = script_of(&error.message);
        if self.told.len() >= MOST || self.told.contains(script) {
            return false;
        }
        self.told.insert(script.to_owned());
        true
    }
}

impl Session {
    pub(crate) fn forgive_scripts(&mut self) {
        self.faults.forgiving = true;
    }

    pub(crate) fn forgiven(&mut self, outcome: Result<()>) -> Result<()> {
        let Err(error) = outcome else {
            return Ok(());
        };
        if !self.faults.forgiving || GRAVE.contains(&error.code) {
            return Err(error);
        }
        if self.faults.is_news(&error) {
            eprintln!("{error}");
            if let Some(mut log) = self.world.resource_mut::<EventLog>() {
                log.push(error.code, error.message.to_string());
            }
        }
        Ok(())
    }

    pub(crate) fn advance(&mut self) -> Result<bool> {
        self.step()?;
        let leaves = self.wants_out();
        match self.travel() {
            Ok(went) => went
                .iter()
                .flat_map(|(_, problems)| problems)
                .for_each(|problem| eprintln!("{problem}")),
            Err(error) => eprintln!("{error}"),
        }
        Ok(leaves)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use thrust_ecs::{ScheduleBuilder, World};
    use thrust_play::Clock;
    use thrust_reload::Project;

    fn broken(world: &mut World) -> Result<()> {
        let step = world.resource::<Clock>().map_or(0, |clock| clock.step);
        Err(Error::new("script.error", format!("a wrong number {step}")))
    }

    fn lost(_: &mut World) -> Result<()> {
        Err(Error::new("script.runtime", "no runtime"))
    }

    fn project(systems: fn(&mut ScheduleBuilder)) -> Project {
        Project {
            systems,
            ..thrust_play::lua::slots::PROJECT
        }
    }

    fn session(name: &str, systems: fn(&mut ScheduleBuilder)) -> Session {
        let root = std::env::temp_dir().join(format!("thrust-faults-{name}-{}", std::process::id()));
        let mut session = Session::built(&project(systems), &root).unwrap();
        session.load(&json!({})).unwrap();
        session
    }

    fn told(session: &Session) -> usize {
        let log = session.world.resource::<EventLog>().unwrap();
        log.since(0).filter(|event| event.code == "script.error").count()
    }

    #[test]
    fn a_shipped_game_goes_on_after_an_error_of_a_script_and_tells_it_once() {
        let mut session = session("on", |builder| {
            builder.add(broken);
        });
        assert!(session.step().is_err());
        session.forgive_scripts();
        for _ in 0..5 {
            assert!(!session.advance().unwrap());
        }
        assert_eq!((session.at(), told(&session)), (6, 1));
    }

    #[test]
    fn an_error_is_known_by_its_script_whatever_its_line() {
        let place = "C:/game/scripts/Door.cs";
        assert_eq!(
            script_of(&format!("{place}:12: NullReferenceException: x")),
            place
        );
        assert_eq!(script_of("game::door::run: no door: 5"), "game::door::run");
        assert_eq!(script_of("no door"), "no door");
    }

    #[test]
    fn an_error_that_is_not_from_a_script_still_stops_the_game() {
        let mut session = session("off", |builder| {
            builder.add(lost);
        });
        session.forgive_scripts();
        assert_eq!(session.advance().unwrap_err().code, "script.runtime");
    }
}

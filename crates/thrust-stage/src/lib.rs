mod actors;
mod arm;
#[cfg(feature = "live")]
mod bakery;
#[cfg(feature = "live")]
mod beat;
mod between;
mod boards;
mod breaking;
mod chase;
mod cloths;
mod coarse;
mod crashes;
#[cfg(test)]
mod crowd;
mod curtain;
mod each;
mod eye;
mod faults;
mod films;
mod finish;
mod flat;
mod flat_ways;
mod footing;
mod gadgets;
mod grasps;
#[cfg(feature = "vr")]
mod headset;
#[cfg(feature = "live")]
mod history;
mod keys;
mod language;
#[cfg(feature = "live")]
mod laps;
mod loader;
#[cfg(feature = "loose")]
mod loose;
mod maker;
mod menu_keys;
#[cfg(any(test, not(feature = "live")))]
mod mods;
#[cfg(feature = "rays")]
mod needs;
mod online;
mod pane;
mod paths;
mod paused;
mod phone;
mod physics;
#[cfg(feature = "live")]
mod picking;
mod picture;
#[cfg(feature = "live")]
mod probes;
mod ready;
mod reel;
mod rolls;
mod rules;
mod saves;
mod scene;
mod screen;
#[cfg(feature = "live")]
mod server;
mod session;
mod settings;
mod shapes;
mod shards;
mod shipped;
mod solids;
mod sound;
mod strands;
mod thumbs;
#[cfg(feature = "live")]
mod together;
#[cfg(feature = "rays")]
mod traced;
mod travel;
#[cfg(feature = "trial")]
pub mod trial;
#[cfg(feature = "live")]
mod tries;
#[cfg(feature = "live")]
mod walk;
mod wide;
mod widgets;

#[cfg(feature = "live")]
use std::path::PathBuf;
use std::process::ExitCode;
#[cfg(feature = "live")]
use thrust_core::{Error, Result};
use thrust_reload::Project;

#[cfg(feature = "live")]
fn try_on(mut paths: impl Iterator<Item = PathBuf>) -> Result<()> {
    let missing = || Error::new("stage.headset", "folder, library, scene and cache are needed");
    let mut path = || paths.next().ok_or_else(missing);
    let [root, library, scene, cache] = [path()?, path()?, path()?, path()?];
    let spot = headset::Spot {
        title: "Thrust Editor",
        root: &root,
        cache: &cache,
        traced: settings::traced(&root).is_some(),
    };
    let source = match std::env::var("THRUST_HEADSET") {
        Ok(order) => headset::simulated(&order, &spot)?,
        Err(_) => headset::find(&spot)?,
    };
    let mut session = session::Session::live(&library, &root)?;
    for problem in session.load(&settings::scene(&scene)?)? {
        eprintln!("{problem}");
    }
    let file = scene.file_name().unwrap_or_default().to_string_lossy();
    session.call(file.split('.').next().unwrap_or_default());
    headset::wear(session, source, None)
}

#[cfg(feature = "live")]
fn attend() -> Result<()> {
    let mut words = std::env::args_os().skip(1);
    if words.next().is_some_and(|word| word == "--headset") {
        return try_on(words.map(PathBuf::from));
    }
    let mut words = std::env::args_os().skip(1);
    if words.next().is_some_and(|word| word == "--bake") {
        return bakery::run(&words.map(PathBuf::from).collect::<Vec<_>>());
    }
    let mut words = std::env::args_os().skip(1);
    if words.next().is_some_and(|word| word == "--try") {
        return tries::run(&words.map(PathBuf::from).collect::<Vec<_>>());
    }
    let mut words = std::env::args_os().skip(1);
    if words.next().is_some_and(|word| word == "--together") {
        return together::run(words.map(PathBuf::from));
    }
    let missing = || {
        Error::new(
            "stage.editor",
            "this program is started by the Thrust editor, export the project to get a game",
        )
    };
    let address = std::env::var(thrust_wire::ADDRESS).map_err(|_| missing())?;
    let token = std::env::var(thrust_wire::TOKEN).map_err(|_| missing())?;
    let mut paths = std::env::args_os().skip(1).map(PathBuf::from);
    let mut path = || paths.next().ok_or_else(missing);
    server::run(&address, &token, &path()?)
}

#[cfg(feature = "live")]
pub fn serve() -> ExitCode {
    match attend() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(feature = "loose")]
pub fn play_packed() -> thrust_core::Result<()> {
    shipped::run(session::Session::packed)
}

#[cfg(feature = "loose")]
pub fn play_loose() -> ExitCode {
    shown(play_packed())
}

pub fn play(project: Project) -> ExitCode {
    shown(shipped::run(|folder| session::Session::built(&project, folder)))
}

fn shown(outcome: thrust_core::Result<()>) -> ExitCode {
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            let mut text = error.to_string();
            if let Some(folder) = crashes::failed(&error) {
                text = format!("{text}\n\n{}", folder.display());
            }
            thrust_platform::show_error("Thrust", &text);
            ExitCode::FAILURE
        }
    }
}

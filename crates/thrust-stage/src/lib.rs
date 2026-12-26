mod actors;
mod eye;
mod finish;
mod flat;
#[cfg(feature = "live")]
mod history;
#[cfg(feature = "live")]
mod laps;
mod loader;
#[cfg(feature = "loose")]
mod loose;
mod paths;
mod people;
mod physics;
#[cfg(feature = "live")]
mod picking;
mod picture;
#[cfg(feature = "live")]
mod probes;
mod saves;
mod scene;
mod screen;
#[cfg(feature = "live")]
mod server;
mod session;
mod settings;
mod shapes;
mod shipped;
mod sound;
mod widgets;

#[cfg(feature = "live")]
use std::path::PathBuf;
use std::process::ExitCode;
#[cfg(feature = "live")]
use thrust_core::{Error, Result};
use thrust_reload::Project;

#[cfg(feature = "live")]
fn attend() -> Result<()> {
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
pub fn play_loose() -> ExitCode {
    shown(shipped::run(session::Session::packed))
}

pub fn play(project: Project) -> ExitCode {
    shown(shipped::run(|folder| session::Session::built(&project, folder)))
}

fn shown(outcome: thrust_core::Result<()>) -> ExitCode {
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            thrust_platform::show_error("Thrust", &error.to_string());
            ExitCode::FAILURE
        }
    }
}

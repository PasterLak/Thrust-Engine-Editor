use crate::session::{STEP, Session};
use crate::{settings, shipped};
use serde_json::{Value, json};
use std::io::Write;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use thrust_core::{Error, Result};
use thrust_ecs::World;
use thrust_play::{Multiplayer, NetState, Synced};

const SIZE: [u32; 2] = [960, 540];
const HERE: &str = "127.0.0.1";

#[derive(Default)]
pub struct Teller(String);

impl Teller {
    pub fn tell(&mut self, world: &World) {
        let Some(own) = world.resource::<Multiplayer>() else {
            return;
        };
        let things = world
            .entities()
            .filter(|entity| world.get::<Synced>(*entity).is_some());
        let state = match own.state {
            NetState::Alone => "alone",
            NetState::Joining => "joining",
            NetState::Hosting => "hosting",
            NetState::Playing => "playing",
        };
        let told = json!({
            "pair": state,
            "players": own.count,
            "things": things.count(),
            "trouble": own.trouble,
        });
        let told = told.to_string();
        if self.0 != told {
            let mut out = std::io::stdout();
            let _ = writeln!(out, "{told}").and_then(|()| out.flush());
            self.0 = told;
        }
    }
}

fn blind(mut session: Session, mut teller: Teller) -> Result<()> {
    let pace = Duration::from_secs_f32(STEP);
    let mut next = Instant::now();
    while !session.advance()? {
        teller.tell(&session.world);
        next = (next + pace).max(Instant::now());
        std::thread::sleep(next.saturating_duration_since(Instant::now()));
    }
    Ok(())
}

pub fn run(mut paths: impl Iterator<Item = PathBuf>) -> Result<()> {
    let missing = || {
        Error::new(
            "stage.together",
            "a seat, folder, library, scene and name are needed",
        )
    };
    let mut path = || paths.next().ok_or_else(missing);
    let [seat, root, library, file, name] = [path()?, path()?, path()?, path()?, path()?];
    let hosts = seat.as_os_str() == "host";
    let mut session = Session::live(&library, &root)?;
    session.forgive_scripts();
    let scene = settings::scene(&file)?;
    for problem in session.load(&scene)? {
        eprintln!("{problem}");
    }
    let name = name.to_string_lossy().into_owned();
    session.call(&name);
    session.draft = Some((name, scene));
    session.online.stay_here();
    if let Some(mut own) = session.world.resource_mut::<Multiplayer>() {
        own.host = hosts;
        own.join = if hosts { String::new() } else { HERE.into() };
    }
    let mut teller = Teller::default();
    if hosts {
        session.advance()?;
        teller.tell(&session.world);
    }
    if std::env::var_os("THRUST_EDITOR_SILENT").is_some() {
        return blind(session, teller);
    }
    let settings = settings::read(&root.join("thrust.json"))?;
    let title = settings.get("name").and_then(Value::as_str).unwrap_or("Game");
    let title = format!("{title} ({})", if hosts { 1 } else { 2 });
    let opening = shipped::Opening {
        folder: root,
        title,
        size: SIZE,
        full: false,
        traced: false,
        steady: settings.get("vsync").and_then(Value::as_bool) != Some(false),
        album: None,
        teller: Some(teller),
    };
    shipped::show(session, opening)
}

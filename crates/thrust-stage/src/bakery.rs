use crate::eye::{Eye, places};
use crate::scene;
use crate::screen::Screen;
use crate::server::offscreen;
use crate::session::Session;
use crate::settings::read;
use serde_json::{Value, json};
use std::io::Write;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use thrust_core::math::Vec3;
use thrust_core::{Error, Result};

const SIZE: [u32; 2] = [64, 64];
const PAUSE: Duration = Duration::from_millis(10);

fn tell(news: &Value) {
    println!("{news}");
    let _ = std::io::stdout().flush();
}

pub fn run(paths: &[PathBuf]) -> Result<()> {
    let [root, library, file, cache, light] = paths else {
        return Err(Error::new(
            "stage.bake",
            "folder, library, scene, cache and light are needed",
        ));
    };
    let mut session = Session::live(library, root)?;
    for problem in session.load(&read(file)?)? {
        eprintln!("{problem}");
    }
    let mut show = Screen::new(offscreen()?, None, SIZE, root, cache)?;
    let eye = Eye {
        from: Vec3::ZERO,
        forward: Vec3::NEG_Z,
        angle: 1.0,
        lean: None,
    };
    loop {
        show.draw(&mut session.world, eye, [false, false], 0.0, [0.0; 2])?;
        if show.loading() == 0 && !show.collect() {
            break;
        }
        std::thread::sleep(PAUSE);
    }
    for problem in show.problems.drain(..) {
        eprintln!("{problem}");
    }
    let known = places(&mut session.world)?;
    let (world, registry) = session.parts();
    let still = scene::still(world, registry, &known);
    let order = show.order_light(world, &known, &still)?;
    tell(&json!({ "state": "baking", "seconds": order.estimate()? }));
    let begun = Instant::now();
    let mut done = order.bake(light)?;
    done["state"] = "done".into();
    done["seconds"] = begun.elapsed().as_secs_f32().into();
    tell(&done);
    Ok(())
}

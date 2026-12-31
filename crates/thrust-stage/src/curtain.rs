use crate::flat::font_bytes;
use serde_json::Value;
use std::path::Path;
use std::time::{Duration, Instant};
use thrust_platform::Window;
use thrust_scene::Canvas;

const SIZE: [f32; 2] = [640.0, 132.0];
const DESIGN: f32 = 1080.0;
const SCALES: [f32; 2] = [0.4, 3.0];
const APPROACH: f32 = 0.2;
const LONG_WAIT: u64 = 3;
const PATIENCE: Duration = Duration::from_secs(20);
const CALMING: Duration = Duration::from_secs(1);
const FIRST_STEPS: u32 = 2;
const BLACK: [u8; 4] = [0, 0, 0, 255];
const TRACK: [u8; 4] = [44, 44, 48, 255];
const FULL: [u8; 4] = [235, 235, 240, 255];
const BRIGHT: [u8; 4] = [240, 243, 245, 255];
const DIM: [u8; 4] = [150, 160, 170, 255];

#[cfg_attr(not(feature = "rays"), allow(dead_code))]
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Stage {
    Device,
    Shaders([u32; 2]),
    Scene,
    Light,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hold {
    Waits,
    Steps,
    Gone,
}

struct Words {
    device: String,
    shaders: String,
    scene: String,
    light: String,
    first: String,
    of: String,
}

pub struct Curtain {
    title: String,
    words: Words,
    full: [u8; 4],
    font: Vec<u8>,
    canvas: Option<Canvas>,
    begun: Instant,
    scene: Option<Instant>,
    steps: u32,
    stepped: Option<Instant>,
    shown: f32,
}

fn bar_color(settings: &Value) -> Option<[u8; 4]> {
    let text = settings.get("loading")?.get("color")?.as_str()?;
    let digits = text.strip_prefix('#').filter(|digits| digits.len() == 6)?;
    let [_, red, green, blue] = u32::from_str_radix(digits, 16).ok()?.to_be_bytes();
    Some([red, green, blue, 255])
}

fn share(stage: Stage) -> f32 {
    match stage {
        Stage::Device => 0.03,
        Stage::Shaders([done, total]) => 0.05 + 0.75 * done as f32 / total.max(1) as f32,
        Stage::Scene => 0.85,
        Stage::Light => 0.95,
    }
}

impl Words {
    fn read(settings: &Value) -> Self {
        let own = settings.get("loading");
        let word = |name: &str, usual: &str| {
            let own = own.and_then(|own| own.get(name)).and_then(Value::as_str);
            own.unwrap_or(usual).to_owned()
        };
        Self {
            device: word("device", "Starting the graphics card"),
            shaders: word("shaders", "Preparing shaders"),
            scene: word("scene", "Building the scene"),
            light: word("light", "Lighting the scene"),
            first: word("first", "only on the first start"),
            of: word("of", "/"),
        }
    }

    fn status(&self, stage: Stage, seconds: u64) -> String {
        match stage {
            Stage::Device => self.device.clone(),
            Stage::Scene => self.scene.clone(),
            Stage::Light => self.light.clone(),
            Stage::Shaders([_, 0]) => self.shaders.clone(),
            Stage::Shaders([done, total]) if seconds < LONG_WAIT => {
                format!("{} {done} {} {total}", self.shaders, self.of)
            }
            Stage::Shaders([done, total]) => {
                format!(
                    "{} {done} {} {total}, {seconds} s, {}",
                    self.shaders, self.of, self.first
                )
            }
        }
    }
}

impl Curtain {
    pub fn new(title: &str, settings: &Value, folder: &Path) -> Self {
        Self {
            title: title.to_owned(),
            words: Words::read(settings),
            full: bar_color(settings).unwrap_or(FULL),
            font: font_bytes(folder).unwrap_or_default(),
            canvas: None,
            begun: Instant::now(),
            scene: None,
            steps: 0,
            stepped: None,
            shown: 0.0,
        }
    }

    pub fn hangs(&mut self, lacks_ground: bool, loading: bool, restless: bool) -> Hold {
        if lacks_ground {
            return Hold::Waits;
        }
        if self.scene.get_or_insert_with(Instant::now).elapsed() >= PATIENCE {
            return Hold::Gone;
        }
        if loading {
            return Hold::Waits;
        }
        if self.steps < FIRST_STEPS {
            self.steps += 1;
            return Hold::Steps;
        }
        let since = *self.stepped.get_or_insert_with(Instant::now);
        if restless && since.elapsed() < CALMING {
            Hold::Waits
        } else {
            Hold::Gone
        }
    }

    #[cfg(feature = "rays")]
    pub fn show(&mut self, window: &Window, stage: Stage) {
        if let Some(canvas) = self.paint(window, stage) {
            window.show_picture(canvas.pixels(), canvas.size);
        }
    }

    pub fn paint(&mut self, window: &Window, stage: Stage) -> Option<&Canvas> {
        let [width, height] = window.size().map(|side| side as f32);
        if width < 1.0 || height < 1.0 {
            return None;
        }
        let scale = (height / DESIGN).min(width / SIZE[0]).clamp(SCALES[0], SCALES[1]);
        let size = SIZE.map(|side| (side * scale) as u32);
        if self.canvas.as_ref().is_none_or(|canvas| canvas.size != size) {
            self.canvas = Some(Canvas::new(&self.font, size).unwrap_or_else(|_| Canvas::blank(size)));
        }
        self.shown += (share(stage) - self.shown).max(0.0) * APPROACH;
        let status = self.words.status(stage, self.begun.elapsed().as_secs());
        let canvas = self.canvas.as_mut()?;
        draw(canvas, scale, (self.shown, self.full), [&self.title, &status]);
        Some(canvas)
    }
}

fn draw(canvas: &mut Canvas, scale: f32, (shown, full): (f32, [u8; 4]), [title, status]: [&str; 2]) {
    canvas.clear(BLACK);
    let mut centered = |text: &str, baseline: f32, size: f32, color| {
        let left = (SIZE[0] * scale - canvas.width(text, size * scale)) * 0.5;
        canvas.text(text, [left.max(0.0), baseline * scale], size * scale, color);
    };
    centered(title, 38.0, 34.0, BRIGHT);
    centered(status, 116.0, 18.0, DIM);
    let bar = |part: f32| [0.0, 70.0 * scale, SIZE[0] * scale * part, 6.0 * scale];
    canvas.round(bar(1.0), 3.0 * scale, TRACK);
    canvas.round(bar(shown.clamp(0.01, 1.0)), 3.0 * scale, full);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_only_grows_and_the_words_can_be_changed() {
        let steps = [
            Stage::Device,
            Stage::Shaders([0, 0]),
            Stage::Shaders([30, 60]),
            Stage::Shaders([60, 60]),
            Stage::Scene,
        ]
        .map(share);
        assert!(steps.windows(2).all(|pair| pair[0] < pair[1]) && steps[4] < 1.0);
        let words = Words::read(&serde_json::json!({ "loading": { "scene": "Строим деревню" } }));
        assert_eq!(words.status(Stage::Scene, 0), "Строим деревню");
        assert_eq!(
            words.status(Stage::Shaders([7, 60]), 1),
            "Preparing shaders 7 / 60"
        );
        assert_eq!(
            words.status(Stage::Shaders([7, 60]), 12),
            "Preparing shaders 7 / 60, 12 s, only on the first start"
        );
    }

    #[test]
    fn it_waits_for_models_and_lets_the_game_take_its_first_steps() {
        let mut curtain = Curtain::new("Game", &Value::Null, Path::new("."));
        assert_eq!(curtain.hangs(false, true, false), Hold::Waits);
        assert_eq!(curtain.hangs(false, false, false), Hold::Steps);
        assert_eq!(curtain.hangs(false, true, false), Hold::Waits);
        assert_eq!(curtain.hangs(false, false, true), Hold::Steps);
        assert_eq!(curtain.hangs(false, false, true), Hold::Waits);
        assert_eq!(curtain.hangs(false, false, false), Hold::Gone);
    }

    #[test]
    fn without_ground_the_game_never_begins() {
        let mut curtain = Curtain::new("Game", &Value::Null, Path::new("."));
        curtain.scene = Instant::now().checked_sub(PATIENCE);
        assert_eq!(curtain.hangs(true, true, false), Hold::Waits);
        assert_eq!(curtain.hangs(false, true, false), Hold::Gone);
    }

    #[test]
    fn a_picture_is_drawn_even_without_a_font() {
        let mut canvas = Canvas::blank([640, 132]);
        draw(&mut canvas, 1.0, (0.5, FULL), ["Game", "Loading"]);
        assert!(canvas.pixels().contains(&u32::from_le_bytes(FULL)));
    }
}

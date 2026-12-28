use crate::launch;
use crate::settings::Form;
use crate::work::{Act, Mood, Work};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::Instant;
use thrust_ui::{Icon, Rect, Theme, Tone, with_alpha};
use thrust_wire::{number, text};

const SIZES: [[u32; 2]; 4] = [[1280, 720], [1920, 1080], [2560, 1440], [3840, 2160]];
const LEVELS: [(&str, u32, f32); 3] = [("draft", 64, 0.0), ("good", 512, 0.02), ("best", 4096, 0.007)];
const VIEWS: [&str; 2] = ["camera", "window"];
const SMALLEST: f32 = 16.0;
const LARGEST: f32 = 7680.0;

#[derive(Default)]
pub struct Rendering {
    pub state: String,
    pub share: f32,
    pub since: Option<Instant>,
    pub file: Option<PathBuf>,
}

impl Rendering {
    pub fn is_busy(&self) -> bool {
        matches!(self.state.as_str(), "preparing" | "working")
    }
}

struct Wanted {
    size: [u32; 2],
    level: usize,
    view: usize,
    light: bool,
}

impl Wanted {
    fn of(settings: &Value) -> Self {
        let own = settings.get("render").unwrap_or(&Value::Null);
        let size = thrust_wire::numbers::<2>(own.get("size")).unwrap_or([1920.0, 1080.0]);
        let level = LEVELS.iter().position(|level| level.0 == text(own, "level"));
        Self {
            size: size.map(|side| side.clamp(SMALLEST, LARGEST) as u32),
            level: level.unwrap_or(1),
            view: usize::from(text(own, "view") == VIEWS[1]),
            light: own.get("light").and_then(Value::as_bool) == Some(true),
        }
    }

    fn write(&self) -> Value {
        json!({
            "size": self.size, "level": LEVELS[self.level].0, "view": VIEWS[self.view], "light": self.light,
        })
    }
}

pub(crate) fn free_name(folder: &Path, scene: &str) -> PathBuf {
    let named = |number: u32| folder.join(format!("{scene} {number}.png"));
    let free = (1..).map(named).find(|file| !file.exists());
    free.unwrap_or_else(|| named(0))
}

impl Work {
    pub fn render_folder(&self) -> PathBuf {
        self.project.root.join("renders")
    }

    pub(crate) fn render(&mut self) {
        if self.rendering.is_busy() {
            return;
        }
        if self.flat {
            let words = self.t("render.flat");
            return self.tell(words, Mood::Bad);
        }
        if self.stage.is_none() {
            let words = self.t("render.wait");
            return self.tell(words, Mood::Bad);
        }
        let wanted = Wanted::of(&self.project.settings);
        let (_, samples, noise) = LEVELS[wanted.level];
        let file = free_name(&self.render_folder(), &self.scene);
        self.say(json!({
            "do": "still", "width": wanted.size[0], "height": wanted.size[1], "samples": samples,
            "noise": (noise > 0.0).then_some(noise), "light": wanted.light,
            "game": wanted.view == 0, "file": file.to_string_lossy(),
        }));
        "preparing".clone_into(&mut self.rendering.state);
        self.rendering.share = 0.0;
        self.rendering.since = Some(Instant::now());
    }

    pub(crate) fn hear_still(&mut self, message: &Value) {
        let state = text(message, "state");
        self.rendering.share = number(message, "samples") as f32 / number(message, "of").max(1.0) as f32;
        match state {
            "done" => {
                self.rendering.file = Some(text(message, "file").into());
                let words = format!("{}: {:.0} s", self.t("render.done"), number(message, "seconds"));
                self.tell(words, Mood::Good);
            }
            "failed" => {
                let words = match text(message, "code") {
                    "shader.compiler" => self.t("render.compiler").to_owned(),
                    "gpu.loader" => self.t("render.vulkan").to_owned(),
                    "render.rays" | "stage.rays" => self.t("render.rays").to_owned(),
                    "still.camera" => self.t("render.camera").to_owned(),
                    "still.flat" => self.t("render.flat").to_owned(),
                    _ => text(message, "text").to_owned(),
                };
                self.tell(words, Mood::Bad);
            }
            _ => {}
        }
        state.clone_into(&mut self.rendering.state);
    }
}

pub(crate) fn page(form: &mut Form, work: &mut Work) {
    let mut wanted = Wanted::of(&work.project.settings);
    let before = wanted.write();
    form.head(Icon::Camera, work.t("render.what"));
    let views = VIEWS.map(|name| work.word("render.pick", name));
    if let Some(index) = form.choice(work.t("render.view"), &views, wanted.view) {
        wanted.view = index;
    }
    let names = SIZES.map(|[_, height]| match height {
        2160 => "4K".to_owned(),
        height => format!("{height}p"),
    });
    let known = SIZES.iter().position(|size| *size == wanted.size);
    if let Some(index) = form.choice(work.t("render.size"), &names, known.unwrap_or(SIZES.len())) {
        wanted.size = SIZES[index];
    }
    for (index, key) in ["render.width", "render.height"].into_iter().enumerate() {
        let side = wanted.size[index] as f32;
        if let Some(side) = form.number(work.t(key), side, 2.0, [SMALLEST, LARGEST]) {
            wanted.size[index] = side as u32;
        }
    }
    let levels = LEVELS.map(|level| work.word("render.pick", level.0));
    if let Some(index) = form.choice(work.t("render.level"), &levels, wanted.level) {
        wanted.level = index;
    }
    if form.toggle(work.t("render.light"), wanted.light) {
        wanted.light = !wanted.light;
    }
    form.note(work.t("render.hint"));
    let after = wanted.write();
    if after != before {
        work.set_project("render", after);
    }
    form.rest.take_top(6.0);
    let mut row = form.rest.take_top(34.0);
    if work.rendering.is_busy() {
        progress(form, work, row);
    } else {
        let title = work.t("act.render");
        let wide = form.ui.sign_width(title) + 12.0;
        let place = row.take_left(wide);
        if form
            .ui
            .sign_button("render-start", place, Icon::Camera, title, Tone::Main)
        {
            work.act(Act::Render);
        }
        row.take_left(8.0);
        let title = work.t("render.folder");
        let place = row.take_left(form.ui.sign_width(title));
        let folder = work.render_folder();
        if folder.is_dir()
            && form
                .ui
                .sign_button("render-folder", place, Icon::Folder, title, Tone::Plain)
        {
            launch::folder(&folder);
        }
    }
    form.rest.take_top(10.0);
    let Some(file) = work.rendering.file.clone() else {
        return;
    };
    let high = form.rest.h.min(150.0);
    let mut row = form.rest.take_top(high);
    let place = row.take_left(high);
    form.ui.draw.fill(place, 6.0, with_alpha(Theme::ground(), 255));
    if let Some(cell) = work.thumbs.get(&file) {
        form.ui.draw.thumb(place.inset(4.0, 4.0), cell);
    }
    row.take_left(12.0);
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    let label = row.take_top(24.0);
    form.ui.draw.label(label, &name, Theme::SIZE, Theme::text(), 0.0);
    row.take_top(6.0);
    let title = work.t("render.open");
    let place = Rect::new(row.x, row.y, form.ui.sign_width(title), 30.0);
    if form
        .ui
        .sign_button("render-open", place, Icon::Picture, title, Tone::Plain)
    {
        launch::folder(&file);
    }
}

fn progress(form: &mut Form, work: &mut Work, mut row: Rect) {
    let title = work.t("render.enough");
    let place = row.take_right(form.ui.sign_width(title));
    if form
        .ui
        .sign_button("render-enough", place, Icon::Check, title, Tone::Plain)
    {
        work.act(Act::RenderEnough);
    }
    row.take_right(10.0);
    let bar = row.inset(0.0, 5.0);
    form.ui.draw.fill(bar, 5.0, Theme::ground());
    let share = work.rendering.share.clamp(0.0, 1.0);
    let done = Rect::new(bar.x, bar.y, bar.w * share, bar.h);
    form.ui.draw.fill(done, 5.0, with_alpha(Theme::accent(), 150));
    let words = if work.rendering.state == "preparing" {
        let seconds = work.rendering.since.map_or(0, |since| since.elapsed().as_secs());
        format!("{} · {seconds} s", work.t("render.preparing"))
    } else {
        format!("{} {:.0}%", work.t("state.rendering"), share * 100.0)
    };
    form.ui
        .draw
        .label(bar.inset(10.0, 0.0), &words, Theme::SMALL, Theme::text(), 0.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_picture_never_takes_the_place_of_an_old_one() {
        let folder = std::env::temp_dir().join(format!("thrust-renders-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("main 1.png"), []).unwrap();
        assert_eq!(free_name(&folder, "main"), folder.join("main 2.png"));
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn what_is_wanted_is_kept_in_the_project() {
        let usual = Wanted::of(&Value::Null);
        assert_eq!((usual.size, usual.level, usual.view), ([1920, 1080], 1, 0));
        let own = Wanted {
            size: [640, 480],
            level: 2,
            view: 1,
            light: true,
        };
        let read = Wanted::of(&json!({ "render": own.write() }));
        assert_eq!(read.write(), own.write());
    }
}

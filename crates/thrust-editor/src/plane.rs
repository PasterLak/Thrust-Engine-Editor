use crate::view::{Lens, on_plane};
use crate::work::Work;
use serde_json::Value;
use thrust_core::math::{Affine3A, Vec3};
use thrust_play::SCREEN;
use thrust_ui::{Cursor, Icon, Rect, Theme, Ui, with_alpha};

pub const KINDS: [&str; 7] = [
    "Square", "Circle", "Triangle", "polygon", "text", "tiles", "sparks",
];
const NEAREST: f32 = 0.5;
const FARTHEST: f32 = 2000.0;
const MARGIN: f32 = 1.12;
const WIDE: f32 = 16.0 / 9.0;

pub fn settle(work: &mut Work) {
    let flat = work.is_flat();
    if flat == work.flat {
        return;
    }
    work.flat = flat;
    work.flight = crate::view::Flight::default();
    if flat {
        work.flight.lie_flat();
        if let Some((middle, high)) = frame_of_game(work) {
            let away = high * MARGIN * 0.5 / (work.flight.angle * 0.5).tan();
            work.flight.from = Vec3::new(middle.x, middle.y, away.clamp(NEAREST, FARTHEST));
        }
    } else {
        work.brush = None;
    }
}

fn frame_of_game(work: &Work) -> Option<(Vec3, f32)> {
    let things = &work.document.state.things;
    let thing = things.iter().find(|thing| {
        let camera = thing.parts.get("Camera");
        camera.is_some_and(|camera| camera.get("active").and_then(Value::as_bool) != Some(false))
    })?;
    let high = thing.parts.get("Camera")?.get("height").and_then(Value::as_f64);
    let middle = Vec3::from(work.global(thing.id).translation);
    Some((middle, high.map_or(SCREEN, |high| high.max(0.1) as f32)))
}

pub fn navigate(ui: &mut Ui, work: &mut Work, rect: Rect, over: bool) {
    if !over {
        return;
    }
    let lens = Lens::new(&work.flight.view(), rect);
    let ground = |at: [f32; 2]| on_plane(Vec3::Z, Vec3::ZERO, lens.ray(at));
    let at = ui.pointer.at;
    let movement = ui.movement();
    if (ui.pointer.right && !work.hushed || ui.pointer.middle) && movement != [0.0; 2] {
        ui.cursor = Cursor::Move;
        let before = [at[0] - movement[0], at[1] - movement[1]];
        if let (Some(from), Some(to)) = (ground(before), ground(at)) {
            work.flight.from += from - to;
        }
    }
    if ui.pointer.scroll != 0.0
        && let Some(point) = ground(at)
    {
        let old = work.flight.from.z;
        let next = (old * 0.88f32.powf(ui.pointer.scroll)).clamp(NEAREST, FARTHEST);
        work.flight.from = point + (work.flight.from - point) * (next / old);
    }
}

pub fn grid(ui: &mut Ui, work: &Work, lens: &Lens) {
    let eye = work.flight.from;
    let reach = eye.z * 1.4;
    let cell = 10f32.powf((reach / 30.0).max(1.0).log10().ceil());
    let count = (reach / cell).ceil() as i32;
    let middle = (eye / cell).round() * cell;
    for line in -count..=count {
        let away = line as f32 * cell;
        for axis in 0..2 {
            let (mut from, mut to) = (middle.with_z(0.0), middle.with_z(0.0));
            from[axis] += away;
            to[axis] += away;
            from[1 - axis] -= reach;
            to[1 - axis] += reach;
            let own = (from[axis] / cell).round() as i64;
            let (ink, alpha) = match own {
                0 => (Theme::AXES[1 - axis], 150),
                own if own % 10 == 0 => (Theme::text(), 60),
                _ => (Theme::text(), 26),
            };
            if let Some([a, b]) = lens.segment(from, to) {
                ui.draw.line(a, b, 1.0, with_alpha(ink, alpha));
            }
        }
    }
}

fn border(ui: &mut Ui, lens: &Lens, middle: Vec3, high: f32, ink: thrust_ui::Color) {
    let half = Vec3::new(high * 0.5 * WIDE, high * 0.5, 0.0);
    let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0)];
    let points = corners.map(|(x, y)| lens.show(middle.with_z(0.0) + half * Vec3::new(x, y, 0.0)));
    let points: Vec<_> = points.into_iter().flatten().collect();
    ui.draw.path(&points, 1.5, ink);
}

pub fn borders(ui: &mut Ui, work: &Work, lens: &Lens) {
    for (id, icon, _) in &work.marks.1 {
        if *icon != Icon::Camera {
            continue;
        }
        let camera = work.part(*id, "Camera").unwrap_or_default();
        let high = camera.get("height").and_then(Value::as_f64).unwrap_or(10.0) as f32;
        let middle = Vec3::from(work.global(*id).translation);
        border(ui, lens, middle, high, with_alpha(Theme::text(), 90));
    }
    let fixed = ["Sprite", "Text"].iter().any(|part| {
        let part = work.part(work.selection, part);
        part.is_some_and(|part| part.get("on_screen").and_then(Value::as_bool) == Some(true))
    });
    if fixed {
        let (middle, high) = frame_of_game(work).unwrap_or((Vec3::ZERO, SCREEN));
        border(ui, lens, middle, high, with_alpha(Theme::accent(), 170));
    }
}

impl Work {
    fn glass(&self, id: u32) -> Affine3A {
        let game = frame_of_game(self).filter(|_| self.flat && self.is_piece(id));
        game.map_or(Affine3A::IDENTITY, |(middle, high)| {
            let size = Vec3::new(high / SCREEN, high / SCREEN, 1.0);
            Affine3A::from_translation(middle.with_z(0.0)) * Affine3A::from_scale(size)
        })
    }

    pub fn shown(&self, id: u32) -> Affine3A {
        self.glass(id) * self.global(id)
    }

    pub fn shown_above(&self, id: u32) -> Affine3A {
        let parent = self.document.state.find(id).map_or(0, |thing| thing.parent);
        self.glass(id) * self.global(parent)
    }

    pub fn is_flat(&self) -> bool {
        let space = self.document.state.world.get("Space");
        space
            .and_then(|space| space.get("flat")?.as_bool())
            .unwrap_or(false)
    }

    pub fn top_layer(&self) -> i64 {
        let things = self.document.state.things.iter();
        let layers = things.filter_map(|thing| {
            let part = thing.parts.get("Sprite").or_else(|| thing.parts.get("Tiles"));
            let part = part.or_else(|| thing.parts.get("Polygon"))?;
            part.get("layer")?.as_i64()
        });
        layers.max().unwrap_or(0)
    }

    pub fn aspect_of(&self, picture: &str) -> [f32; 2] {
        let size = image::image_dimensions(self.project.places.home("assets").join(picture));
        size.map_or([1.0, 1.0], |(wide, high)| [wide as f32 / high.max(1) as f32, 1.0])
    }
}

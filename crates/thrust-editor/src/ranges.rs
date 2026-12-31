use std::collections::{HashMap, HashSet};
use std::path::Path;
use thrust_play_build::tongues;
use thrust_ui::{Rect, Theme, Ui, id};

const FIELD: f32 = 62.0;
const NARROW: f32 = 110.0;
const PARTS: f64 = 200.0;

#[derive(Default)]
pub struct Ranges {
    pub fields: HashMap<String, [f64; 2]>,
    pub bases: HashMap<String, String>,
    pub hidden: HashSet<String>,
}

pub fn gather(path: &Path, text: &str, parts: &[String], out: &mut Ranges) {
    let Some(tale) = tongues::tale(path) else { return };
    let Ok(own) = (tale.speak)(text, false) else {
        return;
    };
    if let (Some(base), Some(part)) = (own.extends, parts.first()) {
        out.bases.insert(part.clone(), base);
    }
    if let Some(part) = parts.first() {
        out.hidden
            .extend(own.private.iter().map(|name| format!("{part}.{name}")));
    }
    for (name, range, shared) in own.ranges {
        let part = if shared {
            Some("Everyone")
        } else {
            parts.first().map(String::as_str)
        };
        if let Some(part) = part {
            out.fields.insert(format!("{part}.{name}"), range);
        }
    }
}

fn rounded(value: f64, [low, high]: [f64; 2]) -> f64 {
    let wide = high - low;
    let step = if wide >= 20.0 {
        1.0
    } else {
        10_f64.powf((wide / PARTS).log10().ceil())
    };
    let value = (value / step).round() * step;
    ((value * 1000.0).round() / 1000.0).clamp(low, high)
}

pub fn field(
    ui: &mut Ui,
    name: (&str, &str, u32),
    rect: Rect,
    value: f64,
    range: [f64; 2],
    speed: f64,
) -> Option<f64> {
    let [low, high] = range;
    let mut rest = rect;
    let mut given = None;
    if rect.w >= NARROW && high > low {
        let number = rest.take_right(FIELD);
        rest.take_right(9.0);
        let place = std::mem::replace(&mut rest, number).inset(6.0, 0.0);
        let held = ui.touch(id((name, "range")), place.inset(-6.0, 0.0));
        let share = ((value - low) / (high - low)).clamp(0.0, 1.0) as f32;
        let track = Rect::new(place.x, place.center()[1] - 2.0, place.w, 4.0);
        ui.draw.fill(track, 2.0, Theme::hover());
        let done = Rect::new(track.x, track.y, track.w * share, track.h);
        ui.draw.fill(done, 2.0, Theme::accent());
        let size = if held.over || held.down { 7.0 } else { 6.0 };
        ui.draw.dot(
            [place.x + place.w * share, place.center()[1]],
            size,
            Theme::accent(),
        );
        if held.down {
            let at = f64::from((ui.pointer.at[0] - place.x) / place.w.max(1.0));
            given = Some(rounded(low + (high - low) * at.clamp(0.0, 1.0), range));
        }
    }
    let typed = ui.number(name, rest, value, speed, None);
    let next = given.or(typed)?.clamp(low, high);
    (next != value).then_some(next)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_of_a_script_reach_the_properties() {
        let mut out = Ranges::default();
        let text = "extends Body\nhealth = 10 in 0 to 100\nshared luck = 0.5 in 0 to 1\nword = \"a\"\n";
        gather(Path::new("scripts/hero.thrust"), text, &["Hero".into()], &mut out);
        assert_eq!(
            (out.fields["Hero.health"], out.fields["Everyone.luck"]),
            ([0.0, 100.0], [0.0, 1.0])
        );
        assert_eq!(out.fields.len(), 2);
        assert_eq!(out.bases["Hero"], "Body");
        assert_eq!(rounded(33.4, [0.0, 100.0]), 33.0);
        assert_eq!(rounded(0.4321, [0.0, 1.0]), 0.43);
        assert_eq!(rounded(2.0, [0.0, 1.0]), 1.0);
    }
}

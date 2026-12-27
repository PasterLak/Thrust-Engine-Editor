use super::finder::Want;
use super::kinds::{Group, Kind};
use super::view::{HEAD, WIDE as CARD, ink_of, shown, title};
use super::{Easel, socket_word};
use crate::blocks::View;
use crate::work::Work;
use thrust_ui::{Icon, Rect, Theme, Ui, id};

pub const WIDE: f32 = 176.0;
const LINE: f32 = 25.0;

pub fn show(ui: &mut Ui, work: &Work, easel: &mut Easel, rect: Rect) -> Option<&'static Kind> {
    ui.draw.fill(rect, 0.0, Theme::panel());
    let edge = Rect::new(rect.right() - 1.0, rect.y, 1.0, rect.h);
    ui.draw.fill(edge, 0.0, Theme::edge());
    let count = |index: usize, group: Group| {
        if easel.shut.contains(&index) {
            0
        } else {
            shown().filter(|kind| kind.group == group).count()
        }
    };
    let lines: usize = Group::ALL
        .iter()
        .enumerate()
        .map(|(index, (group, _))| 1 + count(index, *group))
        .sum();
    let offset = ui.scroll("shades-shelf-rows", rect, lines as f32 * LINE + 12.0);
    let mut y = rect.y + 6.0 - offset;
    let mut taken = None;
    let mut clicked = None;
    ui.draw.push_clip(rect);
    for (index, (group, key)) in Group::ALL.iter().enumerate() {
        let mut line = Rect::new(rect.x + 6.0, y, rect.w - 14.0, LINE);
        y += LINE;
        let shut = easel.shut.contains(&index);
        let held = ui.touch(id(("shades-group", index)), line);
        if held.clicked {
            if shut {
                easel.shut.retain(|known| *known != index);
            } else {
                easel.shut.push(index);
            }
        }
        let icon = if shut { Icon::Right } else { Icon::Down };
        let mark = line.take_left(16.0);
        ui.icon(icon, mark.center(), 9.0, Theme::faint());
        let words = work.t(match *key {
            "input" => "shades.input",
            "value" => "shades.value",
            "pattern" => "shades.pattern",
            "math" => "shades.math",
            "vector" => "shades.vector",
            "color" => "shades.color",
            _ => "shades.surface",
        });
        ui.draw.label(line, words, Theme::SMALL, Theme::soft(), 0.0);
        if shut {
            continue;
        }
        for kind in shown().filter(|kind| kind.group == *group) {
            let row = Rect::new(rect.x + 8.0, y + 1.0, rect.w - 18.0, LINE - 2.0);
            y += LINE;
            if row.bottom() < rect.y || row.y > rect.bottom() {
                continue;
            }
            let held = ui.touch(id(("shades-kind", kind.id)), row);
            let ink = if held.over || held.down {
                Theme::hover()
            } else {
                Theme::raised()
            };
            ui.draw.fill(row, 5.0, ink);
            let mut inner = row.inset(6.0, 0.0);
            ui.draw
                .fill(inner.take_left(4.0).inset(0.0, 5.0), 2.0, ink_of(kind.group));
            inner.take_left(7.0);
            ui.draw
                .label(inner, title(work.language, kind), 13.0, Theme::text(), 0.0);
            let tip = crate::words::find(work.language, &format!("shade.{}.tip", kind.id));
            ui.tooltip(held, row, tip.unwrap_or_default());
            if held.clicked && !ui.travelled() {
                clicked = Some(kind);
            } else if held.down && ui.travelled() && !row.contains(ui.pointer.at) {
                taken = Some(kind);
            }
        }
    }
    ui.draw.pop_clip();
    if let Some(kind) = clicked {
        let (pan, zoom) = easel.sights.get(&easel.path).copied().unwrap_or(([0.0; 2], 1.0));
        let view = View {
            rest: easel.rest,
            pan,
            zoom,
        };
        let middle = view.inside([
            easel.rest.x + easel.rest.w * 0.4,
            easel.rest.y + easel.rest.h * 0.35,
        ]);
        let mut place = [middle[0] - CARD * 0.5, middle[1]];
        while easel
            .graph
            .nodes
            .iter()
            .any(|node| (node.at[0] - place[0]).abs() < 12.0 && (node.at[1] - place[1]).abs() < HEAD)
        {
            place = [place[0] + 26.0, place[1] + HEAD + 4.0];
        }
        easel.plant(kind, 0, Want::Add(place), place);
    }
    if lines == 0 {
        let words = socket_word(work.language, "bench.nothing");
        ui.draw.label(rect, words, Theme::SMALL, Theme::faint(), 0.5);
    }
    taken
}

use crate::builder::Job;
use crate::document::Kind;
use crate::work::{Act, Work};
use crate::{menu, palette, signs};
use thrust_ui::{Icon, Rect, Theme, Tone, Ui, id, with_alpha};
use thrust_wire::number;

pub fn bar(ui: &mut Ui, work: &mut Work, rect: Rect) {
    ui.draw.fill(rect, 0.0, Theme::panel());
    ui.draw.fill(
        Rect::new(rect.x, rect.bottom() - 1.0, rect.w, 1.0),
        0.0,
        Theme::edge(),
    );
    let mut rest = rect.inset(12.0, 7.0);
    let mark = rest.take_left(18.0);
    let [x, y] = mark.center();
    ui.draw.triangle(
        [[x - 7.0, y + 7.0], [x, y - 8.0], [x + 7.0, y + 7.0]],
        Theme::accent(),
    );
    rest.take_left(8.0);
    for (index, key) in ["menu.project", "menu.make", "menu.edit", "menu.view"]
        .into_iter()
        .enumerate()
    {
        let text = work.t(key);
        let wide = ui.sign_width(text) - 4.0;
        let place = rest.take_left(wide);
        let held = ui.touch(id(("top-menu", index)), place);
        if held.over {
            ui.draw.fill(place, Theme::RADIUS, Theme::raised());
        }
        let mut inner = place.inset(9.0, 0.0);
        let icons = [Icon::Folder, Icon::Plus, Icon::Pen, Icon::Eye];
        let mark = inner.take_left(14.0);
        ui.icon(icons[index], mark.center(), 13.0, Theme::soft());
        inner.take_left(7.0);
        ui.draw.label(inner, text, Theme::SIZE, Theme::text(), 0.0);
        if held.clicked {
            work.menu = Some(menu::top(work, index, [place.x, place.bottom() + 5.0]));
        }
    }
    rest.take_left(12.0);
    let scene = format!("{}  /  {}", work.project.name, work.scene);
    let wide = (ui.draw.width(&scene, Theme::SIZE) + 56.0).min(260.0);
    let place = rest.take_left(wide);
    let held = ui.touch(id("scene-choice"), place);
    let ground = if held.over {
        Theme::hover()
    } else {
        Theme::raised()
    };
    ui.draw.fill(place, Theme::RADIUS, ground);
    let mut inner = place.inset(9.0, 0.0);
    let mark = inner.take_right(12.0);
    ui.icon(Icon::Down, mark.center(), 9.0, Theme::soft());
    let mark = inner.take_left(14.0);
    ui.icon(Icon::Film, mark.center(), 13.0, Theme::accent());
    inner.take_left(7.0);
    ui.draw.label(inner, &scene, Theme::SIZE, Theme::text(), 0.0);
    ui.tooltip(held, place, work.t("hint.scene"));
    if held.clicked || (held.over && ui.right_clicked()) {
        work.menu = Some(menu::scenes(work, [place.x, place.bottom() + 5.0]));
    }
    rest.take_left(10.0);
    let place = work.document.place();
    let count = work.document.notes().count();
    let saved = if work.unsaved() {
        "state.unsaved"
    } else {
        "state.saved"
    };
    let saved = format!("{}  Ctrl+S", work.word("state", &saved[6..]));
    for (icon, act, fits, tip) in [
        (
            Icon::Undo,
            Act::Undo,
            place > 0,
            format!("{}  Ctrl+Z", work.t("act.undo")),
        ),
        (
            Icon::Redo,
            Act::Redo,
            place < count,
            format!("{}  Ctrl+Y", work.t("act.redo")),
        ),
        (Icon::Save, Act::Save, work.unsaved(), saved),
    ] {
        let place = rest.take_left(30.0);
        let held = ui.touch(id(("top-tool", icon as u8)), place);
        if held.over {
            ui.draw.fill(place, Theme::RADIUS, Theme::raised());
        }
        let ink = if fits {
            Theme::text()
        } else {
            with_alpha(Theme::faint(), 130)
        };
        ui.icon(icon, place.center(), 15.0, ink);
        ui.tooltip(held, place, &tip);
        if held.clicked {
            work.act(act);
        }
    }
    let export = format!("{} {}", work.t("act.export"), system_name());
    let wide = ui.sign_width(&export);
    let place = rest.take_right(wide);
    if ui.sign_button("export", place, Icon::Export, &export, Tone::Quiet) {
        work.act(Act::Export(std::env::consts::OS));
    }
    let held = ui.touch(id("export"), place);
    ui.tooltip(held, place, work.t("hint.export"));
    if held.over && ui.right_clicked() {
        let own = |(system, title): &(&'static str, &str)| ((*title).to_owned(), Act::Export(system), false);
        let under = Rect::new(place.right() - 220.0, place.y, 220.0, place.h);
        work.menu = Some(menu::Menu::choices(
            under,
            palette::TARGETS.iter().map(own).collect(),
        ));
    }
    rest.take_right(8.0);
    let middle = rest.take_right(210f32.min(rest.w));
    palette::open_button(ui, work, middle);
}

fn system_name() -> &'static str {
    let own = |(system, _): &&(&str, &str)| *system == std::env::consts::OS;
    palette::TARGETS.iter().find(own).map_or("", |(_, title)| title)
}

pub fn status(ui: &mut Ui, work: &mut Work, rect: Rect) {
    ui.draw.fill(rect, 0.0, Theme::panel());
    ui.draw
        .fill(Rect::new(rect.x, rect.y, rect.w, 1.0), 0.0, Theme::edge());
    let mut rest = rect.inset(12.0, 0.0);
    let bad = work.problems.iter().filter(|problem| problem.severe).count();
    let (ink, text) = match work.building.job {
        Some(job) => {
            let word = if job == Job::Live {
                "state.building"
            } else {
                "state.exporting"
            };
            let seconds = work.now - work.building.since;
            let name = &work.building.name;
            (
                Theme::warn(),
                format!("{}  {seconds:.0} s  {name}", work.word("state", &word[6..])),
            )
        }
        None if work.building.failed => {
            let old = if work.has_stage() { work.t("state.old") } else { "" };
            (Theme::bad(), format!("{} ({bad}). {old}", work.t("state.failed")))
        }
        None if !work.has_stage() => (Theme::warn(), work.t("state.starting").to_owned()),
        None if work.light == "preparing" => (Theme::warn(), work.t("state.light").to_owned()),
        None if work.baked == "baking" => (Theme::warn(), work.t("state.baking").to_owned()),
        None => (Theme::live(), work.t("state.ready").to_owned()),
    };
    let wide = (ui.draw.width(&text, Theme::SMALL) + 22.0).min(rest.w * 0.6);
    let chip = rest.take_left(wide);
    let held = ui.touch(id("status"), chip);
    ui.draw.dot([chip.x + 5.0, chip.center()[1]], 4.0, ink);
    let mut words = chip;
    words.take_left(16.0);
    let color = if held.over { Theme::text() } else { Theme::soft() };
    ui.draw.label(words, &text, Theme::SMALL, color, 0.0);
    ui.tooltip(held, chip, work.t("hint.status"));
    if held.clicked {
        work.act(Act::Log);
    }
    if ui.over(rect) && ui.right_clicked() {
        work.menu = Some(crate::offers::status(work, ui.pointer.at));
    }
    let value = |name: &str| number(&work.status, name);
    let numbers = format!(
        "{:.0} · {:.2} ms · {:.1} ms · GPU {:.1} ms · {:.0}k",
        value("count"),
        value("step_ms"),
        value("frame_ms"),
        value("gpu_ms"),
        value("triangles") / 1000.0,
    );
    if work.has_stage() {
        let wide = ui.draw.width(&numbers, Theme::SMALL) + 16.0;
        let place = rest.take_right(wide);
        let held = ui.touch(id("status-numbers"), place);
        let ink = if held.over { Theme::soft() } else { Theme::faint() };
        ui.draw.label(place, &numbers, Theme::SMALL, ink, 1.0);
        ui.tooltip(held, place, work.t("hint.numbers"));
        if held.clicked {
            work.act(Act::Open(crate::drawer::Tab::Speed));
        }
    }
    let hint = if work.captured {
        work.t("hint.captured")
    } else if work.playing {
        work.t("hint.playing")
    } else if work.is_posed(work.selection) {
        work.t("hint.motion")
    } else if work.selected().is_some() {
        work.t("hint.selected")
    } else if work.flat {
        work.t("hint.flat")
    } else {
        work.t("hint.free")
    };
    ui.draw.label(rest, hint, Theme::SMALL, Theme::faint(), 0.5);
}

pub fn history(ui: &mut Ui, work: &mut Work, inner: Rect) {
    let height = 26.0;
    let place = work.document.place();
    let first = work.t("history.first").to_owned();
    let mut rows = vec![(Icon::Flag, first)];
    for note in work.document.notes() {
        let what = match note.name.as_str() {
            _ if note.kind == Kind::Order => work.t("things").to_owned(),
            "" => work.t("things.unnamed").to_owned(),
            name if note.kind == Kind::World => work.word("part", name),
            name => name.to_owned(),
        };
        let mut text = format!("{}: {what}", work.word("history", kind_word(note.kind)));
        if note.kind == Kind::Changed && !note.part.is_empty() {
            text = format!("{text} · {}", work.word("part", &note.part));
        }
        if note.more > 0 {
            text = format!("{text}  +{}", note.more);
        }
        rows.push((signs::of_note(note.kind), text));
    }
    let offset = ui.scroll_from_end("history", inner, rows.len() as f32 * height);
    ui.draw.push_clip(inner);
    let mut wanted = None;
    let first = (offset / height) as usize;
    let seen = (inner.h / height) as usize + 2;
    for (index, (icon, text)) in rows.iter().enumerate().skip(first).take(seen) {
        let y = inner.y + index as f32 * height - offset;
        let row = Rect::new(inner.x, y, inner.w - 8.0, height);
        let held = ui.touch(id(("history", index)), row);
        if index == place {
            ui.draw.fill(row, 4.0, with_alpha(Theme::accent(), 46));
        } else if held.over {
            ui.draw.fill(row, 4.0, Theme::raised());
        }
        let ink = if index > place {
            Theme::faint()
        } else {
            Theme::text()
        };
        let mut line = row.inset(8.0, 0.0);
        let mark = line.take_left(16.0);
        ui.icon(
            *icon,
            mark.center(),
            12.0,
            if index == place {
                Theme::accent()
            } else {
                Theme::faint()
            },
        );
        line.take_left(8.0);
        ui.draw.label(line, text, 13.0, ink, 0.0);
        if held.clicked {
            wanted = Some(index);
        }
    }
    ui.draw.pop_clip();
    if let Some(index) = wanted {
        work.act(Act::Jump(index));
    }
}

fn kind_word(kind: Kind) -> &'static str {
    match kind {
        Kind::Added => "added",
        Kind::Removed => "removed",
        Kind::Changed => "changed",
        Kind::World => "world",
        Kind::Material => "material",
        Kind::Order => "order",
    }
}

fn spot(text: &str) -> Option<(&str, u32)> {
    let rest = &text[text.find("scripts/")?..];
    let end = [".cs:", ".rs:", ".lua:"]
        .iter()
        .find_map(|end| Some(rest.find(end)? + end.len() - 1))?;
    let line: String = rest[end + 1..].chars().take_while(char::is_ascii_digit).collect();
    Some((&rest[..end], line.parse().ok()?))
}

pub fn log(ui: &mut Ui, work: &mut Work, mut inner: Rect) {
    let height = 24.0;
    let count = work.problems.len() + work.events.len();
    if count == 0 {
        ui.draw.label(
            inner.take_top(height),
            work.t("log.empty"),
            Theme::SIZE,
            Theme::faint(),
            0.0,
        );
        return;
    }
    let offset = ui.scroll("log", inner, count as f32 * height);
    ui.draw.push_clip(inner);
    let mut opened = None;
    let row = |index: usize| {
        Rect::new(
            inner.x,
            inner.y + index as f32 * height - offset,
            inner.w - 8.0,
            height,
        )
    };
    for (index, problem) in work.problems.iter().enumerate() {
        let place = row(index);
        let held = ui.touch(id(("problem", index)), place);
        if held.over {
            ui.draw.fill(place, 4.0, Theme::raised());
        }
        let ink = if problem.severe {
            Theme::bad()
        } else {
            Theme::warn()
        };
        ui.draw.dot([place.x + 7.0, place.center()[1]], 3.5, ink);
        let mut line = place;
        line.take_left(18.0);
        if let Some(file) = &problem.file {
            let name = file
                .file_name()
                .map(|name| name.to_string_lossy())
                .unwrap_or_default();
            let text = format!("{name}:{}", problem.line);
            let wide = ui.draw.width(&text, Theme::SMALL) + 12.0;
            ui.draw
                .label(line.take_right(wide), &text, Theme::SMALL, Theme::accent(), 1.0);
            if held.clicked {
                opened = Some(Act::OpenFile(file.clone(), problem.line));
            }
        }
        let text = if problem.detail.is_empty() {
            problem.text.clone()
        } else {
            format!("{}: {}", problem.text, problem.detail)
        };
        ui.draw.label(line, &text, 13.0, Theme::text(), 0.0);
    }
    for (index, event) in work.events.iter().rev().enumerate() {
        let mut place = row(index + work.problems.len());
        if let Some((path, line)) = spot(&event.text) {
            let held = ui.touch(id(("event", index)), place);
            if held.over {
                ui.draw.fill(place, 4.0, Theme::raised());
            }
            if held.clicked {
                opened = Some(Act::OpenFile(work.project.root.join(path), line));
            }
        }
        let ink = if event.bad { Theme::bad() } else { Theme::faint() };
        ui.draw.dot([place.x + 7.0, place.center()[1]], 2.5, ink);
        place.take_left(18.0);
        let text = if event.count > 1 {
            format!("{}  ×{}", event.text, event.count)
        } else {
            event.text.clone()
        };
        ui.draw.label(place, &text, 13.0, Theme::soft(), 0.0);
    }
    ui.draw.pop_clip();
    if let Some(act) = opened {
        work.act(act);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_event_leads_to_its_line() {
        let text = "script.error  a::b: scripts/Bad One.cs:12: IndexOutOfRangeException: x";
        assert_eq!(spot(text), Some(("scripts/Bad One.cs", 12)));
        assert_eq!(spot("x: scripts/a.lua:3: b"), Some(("scripts/a.lua", 3)));
        assert_eq!(spot("build  Live 2.2 s"), None);
    }
}

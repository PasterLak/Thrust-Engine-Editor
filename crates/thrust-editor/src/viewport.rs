use crate::builder::Job;
use crate::document::Thing;
use crate::menu::Menu;
use crate::view::Lens;
use crate::work::{Act, Mood, Work};
use crate::{
    board, carry, colliders, corners, gizmo, graphs, grasp, ground, joints, menu, pieces, plane, rows, sight,
    signals, tiling,
};
use serde_json::{Value, json};
use thrust_core::math::Vec3;
use thrust_ui::{Icon, Rect, Theme, Ui, id, mix, with_alpha};
use thrust_wire::{number, numbers};

pub struct Flying {
    pub way: [f32; 3],
    pub fast: bool,
}

fn waiting(ui: &mut Ui, work: &Work, rect: Rect) {
    let card = rect.middle(460.0f32.min(rect.w - 20.0), 132.0);
    ui.draw.fill(rect, 0.0, Theme::ground());
    ui.draw.fill(card, 12.0, Theme::panel());
    ui.draw.frame(card, 12.0, 1.0, Theme::edge());
    let mut rest = card.inset(22.0, 18.0);
    let failed = work.building.job.is_none() && work.building.failed;
    let title = match work.building.job {
        Some(Job::Live) => format!("{}  {}", work.t("state.building"), work.building.name),
        Some(Job::Export(_)) => work.t("state.exporting").to_owned(),
        None if failed => work.t("state.failed").to_owned(),
        None => format!("{}  {:.0} s", work.doing_now(), work.now - work.asked_stage),
    };
    ui.draw
        .label(rest.take_top(26.0), &title, 17.0, Theme::text(), 0.0);
    let hint = match work.building.job {
        _ if failed => "",
        Some(_) => work.t("state.first"),
        None if work.doing.0 == "shaders" => work.t("doing.shaders.hint"),
        None => "",
    };
    ui.draw
        .label(rest.take_top(26.0), hint, Theme::SMALL, Theme::soft(), 0.0);
    rest.take_top(16.0);
    let track = rest.take_top(4.0);
    ui.draw.fill(track, 2.0, Theme::raised());
    if !failed {
        let place = (work.now * 0.6).fract() as f32;
        ui.draw.push_clip(track);
        let bar = Rect::new(track.x + (track.w + 120.0) * place - 120.0, track.y, 120.0, 4.0);
        ui.draw.fill(bar, 2.0, Theme::accent());
        ui.draw.pop_clip();
    }
}

const BAR: f32 = 44.0;
const QUIET: [&str; 6] = ["Scatter", "Decals", "Rooms", "Profile", "Lens", "Land"];
const FARTHEST_MARK: f32 = 60.0;

fn mark_of(thing: &Thing) -> Option<Icon> {
    let has = |name: &str| thing.parts.contains_key(name);
    if has("Lamp") {
        Some(Icon::Lamp)
    } else if has("WorldPanel") {
        Some(Icon::Button)
    } else if has("Screen") {
        Some(Icon::Picture)
    } else if has("Scan") {
        Some(Icon::Eye)
    } else if has("Baked") {
        Some(Icon::Sun)
    } else if has("Camera") {
        Some(Icon::Camera)
    } else if ["Look", "Sprite", "Tiles", "Text"].into_iter().any(has) || !(has("Sound") || has("Place")) {
        None
    } else {
        Some(if has("Sound") { Icon::Sound } else { Icon::Dot })
    }
}

fn marks(ui: &mut Ui, work: &mut Work, lens: &Lens, usable: bool) -> Option<u32> {
    if work.marks.0 != work.document.edition {
        let things = work.document.state.things.iter();
        let marked = things.filter_map(|thing| {
            let quiet = QUIET.iter().any(|name| thing.parts.contains_key(*name));
            Some((
                thing.id,
                mark_of(thing)?,
                quiet && !thing.parts.contains_key("Lamp"),
            ))
        });
        work.marks = (work.document.edition, marked.collect());
    }
    let mut chosen = None;
    let mut found = Vec::new();
    for (id, icon, quiet) in &work.marks.1 {
        let chosen = work.selection == *id;
        if *quiet && !chosen {
            continue;
        }
        let center = Vec3::from(work.shown(*id).translation);
        if !chosen && lens.away(center) > FARTHEST_MARK {
            continue;
        }
        if let Some(place) = lens.show(center) {
            found.push((*id, *icon, place));
        }
    }
    for (own, icon, place) in found {
        let over =
            usable && (ui.pointer.at[0] - place[0]).hypot(ui.pointer.at[1] - place[1]) < 13.0 * ui.reach();
        let active = over || work.selection == own;
        ui.draw.dot(place, 12.0, with_alpha(Theme::panel(), 200));
        ui.icon(
            icon,
            place,
            13.0,
            if active { Theme::accent() } else { Theme::text() },
        );
        if over {
            chosen = Some(own);
        }
    }
    chosen
}

fn navigate(ui: &mut Ui, work: &mut Work, over: bool, flying: &Flying, delta: f32) {
    if work.through_game {
        return;
    }
    if ui.pointer.right && over && !work.hushed {
        let movement = ui.movement();
        if movement != [0.0; 2] {
            work.flight.turn(movement);
        }
        let way = Vec3::from(flying.way);
        if way != Vec3::ZERO {
            let speed = work.prefs.fly * if flying.fast { 3.5 } else { 1.0 };
            work.flight.fly(way.normalize(), speed * delta);
        }
    }
    if over && ui.pointer.scroll != 0.0 {
        let center = Vec3::from(work.global(work.selection).translation);
        let away = if work.selection == 0 {
            10.0
        } else {
            center.distance(work.flight.from)
        };
        work.flight
            .fly(Vec3::NEG_Z, ui.pointer.scroll * (away * 0.12).clamp(0.3, 12.0));
    }
}

fn notice(ui: &mut Ui, work: &Work, rect: Rect) {
    let Some((text, until, mood)) = &work.notice else {
        return;
    };
    let ink = match mood {
        Mood::Good => Theme::live(),
        Mood::Bad => Theme::bad(),
    };
    let fade = ((until - work.now) * 3.0).clamp(0.0, 1.0) as f32;
    let width = (ui.draw.width(text, Theme::SIZE) + 44.0).min(rect.w - 40.0);
    let top = if work.running {
        rect.y + 14.0
    } else {
        rect.bottom() - 48.0
    };
    let card = Rect::new(rect.center()[0] - width * 0.5, top, width, 34.0);
    ui.draw
        .fill(card, 17.0, with_alpha(Theme::panel(), (240.0 * fade) as u8));
    ui.draw.dot(
        [card.x + 18.0, card.center()[1]],
        4.0,
        with_alpha(ink, (255.0 * fade) as u8),
    );
    let mut inner = card.inset(12.0, 0.0);
    inner.take_left(18.0);
    ui.draw.label(
        inner,
        text,
        Theme::SIZE,
        with_alpha(Theme::text(), (255.0 * fade) as u8),
        0.0,
    );
}

fn timeline(ui: &mut Ui, work: &mut Work, rect: Rect) {
    let kept = numbers::<2>(work.status.get("kept")).unwrap_or_default();
    let step = number(&work.status, "step") as f32;
    let track = Rect::new(rect.x, rect.center()[1] - 2.0, rect.w, 4.0);
    ui.draw.fill(track, 2.0, Theme::raised());
    let last = kept[1].max(step);
    if !work.running || last <= kept[0] {
        return;
    }
    let held = ui.touch(id("timeline"), rect);
    let part = ((step - kept[0]) / (last - kept[0])).clamp(0.0, 1.0);
    let done = Rect::new(track.x, track.y, track.w * part, 4.0);
    ui.draw.fill(
        done,
        2.0,
        if work.playing {
            Theme::live()
        } else {
            Theme::accent()
        },
    );
    ui.draw.dot(
        [done.right(), track.center()[1]],
        if held.over || held.down { 7.0 } else { 5.0 },
        Theme::text(),
    );
    if held.down && (held.started || held.moved[0] != 0.0) {
        let wanted = ((ui.pointer.at[0] - rect.x) / rect.w.max(1.0)).clamp(0.0, 1.0);
        let step = kept[0] + (last - kept[0]) * wanted;
        work.act(Act::Rewind(step.round() as u32));
    }
}

fn transport(ui: &mut Ui, work: &mut Work, rect: Rect) {
    ui.draw.fill(rect, 0.0, Theme::panel());
    if ui.over(rect) && ui.right_clicked() {
        work.menu = Some(crate::offers::game(work, ui.pointer.at));
    }
    let mut rest = rect.inset(10.0, 7.0);
    let play = rest.take_left(44.0);
    let (icon, tip) = if work.playing {
        (Icon::Pause, "act.pause")
    } else {
        (Icon::Play, "act.play")
    };
    let tone = if work.running {
        thrust_ui::Tone::Live
    } else {
        thrust_ui::Tone::Main
    };
    let tip = format!("{}  F5", work.t(tip));
    if ui.icon_button("play", play, icon, tone, &tip) {
        work.act(Act::Play);
    }
    rest.take_left(6.0);
    let tip = format!("{}  F10", work.t("act.step"));
    if ui.icon_button(
        "step",
        rest.take_left(34.0),
        Icon::Step,
        thrust_ui::Tone::Quiet,
        &tip,
    ) {
        work.act(Act::Step);
    }
    let tip = format!("{}  Shift+F5", work.t("act.stop"));
    let (wide, tone) = if work.running {
        rest.take_left(6.0);
        (44.0, thrust_ui::Tone::Stop)
    } else {
        (34.0, thrust_ui::Tone::Quiet)
    };
    if ui.icon_button("stop", rest.take_left(wide), Icon::Stop, tone, &tip) {
        work.act(Act::Stop);
    }
    if work.running {
        rest.take_left(6.0);
    }
    let tip = format!("{}  Shift+F6", work.t("act.here"));
    let extra = if work.running { 22.0 } else { 0.0 };
    if rect.w >= 176.0 + extra
        && ui.icon_button(
            "here",
            rest.take_left(34.0),
            Icon::Flag,
            thrust_ui::Tone::Quiet,
            &tip,
        )
    {
        work.act(Act::PlayHere);
    }
    let worn = work.project.settings.get("vr").and_then(Value::as_bool) == Some(true);
    let extra = if worn { extra + 38.0 } else { extra };
    if worn && rect.w >= 176.0 + extra {
        let (key, tone, act) = if work.goggles.is_busy() {
            ("act.unwear", thrust_ui::Tone::Stop, Act::TakeOff)
        } else {
            ("act.wear", thrust_ui::Tone::Quiet, Act::Wear)
        };
        rest.take_left(4.0);
        if ui.icon_button("wear", rest.take_left(34.0), Icon::Goggles, tone, work.t(key)) {
            work.act(act);
        }
    }
    let shared = work.pair.is_busy() || work.document.state.world.contains_key("Multiplayer");
    let extra = if shared { extra + 38.0 } else { extra };
    if shared && rect.w >= 176.0 + extra {
        let (key, tone) = if work.pair.is_busy() {
            ("act.part", thrust_ui::Tone::Stop)
        } else {
            ("act.together", thrust_ui::Tone::Quiet)
        };
        rest.take_left(4.0);
        if ui.icon_button("together", rest.take_left(34.0), Icon::Person, tone, work.t(key)) {
            work.act(Act::Together);
        }
    }
    let tone = if work.through_game {
        thrust_ui::Tone::Plain
    } else {
        thrust_ui::Tone::Quiet
    };
    let tip = format!("{}  F6", work.t("act.game"));
    if rect.w >= 214.0 + extra {
        if ui.icon_button("game", rest.take_right(34.0), Icon::Camera, tone, &tip) {
            work.act(Act::Game);
        }
        rest.take_right(4.0);
    }
    if rect.w >= 252.0 + extra {
        let tone = if work.is_board() {
            thrust_ui::Tone::Main
        } else {
            thrust_ui::Tone::Quiet
        };
        let place = rest.take_right(34.0);
        if ui.icon_button("board", place, Icon::Button, tone, work.t("board.open")) {
            work.act(Act::Board(board::Craft::Toggle));
        }
        rest.take_right(4.0);
    }
    if rect.w >= 294.0 + extra {
        speeds(ui, work, rest.take_right(40.0));
        rest.take_right(8.0);
    }
    if rect.w >= 376.0 + extra {
        let time = number(&work.status, "step") / 60.0;
        let text = format!("{:02}:{:05.2}", (time / 60.0) as u32, time % 60.0);
        ui.draw
            .label(rest.take_right(72.0), &text, Theme::SIZE, Theme::soft(), 1.0);
    }
    if rest.w >= 80.0 {
        timeline(ui, work, rest.inset(14.0, 0.0));
    }
}

fn pick(ui: &Ui, work: &mut Work, lens: &Lens, why: &str) {
    let (from, way) = lens.ray(ui.pointer.at);
    work.say(json!({ "do": "pick", "why": why, "from": from.to_array(), "way": way.to_array() }));
}

fn speeds(ui: &mut Ui, work: &mut Work, rect: Rect) {
    let title = |speed: f32| format!("{speed}×");
    let held = ui.touch(id("speed"), rect);
    let ink = if held.over || work.speed != 1.0 {
        Theme::text()
    } else {
        Theme::soft()
    };
    ui.draw.label(rect, &title(work.speed), Theme::SIZE, ink, 0.5);
    ui.tooltip(held, rect, work.t("act.speed"));
    if held.clicked {
        let speeds = [0.1f32, 0.25, 0.5, 1.0, 2.0, 4.0];
        let choices = speeds.map(|speed| (title(speed), Act::Speed(speed), speed == work.speed));
        work.menu = Some(Menu::choices(rect, choices.into()));
    }
}

fn grid(ui: &mut Ui, work: &Work, lens: &Lens) {
    let eye = work.flight.from;
    let cell = if eye.y.abs() > 40.0 { 10.0 } else { 1.0 };
    let (x, z) = ((eye.x / cell).round() * cell, (eye.z / cell).round() * cell);
    let reach = 24.0 * cell;
    for line in -24..=24 {
        let away = line as f32 * cell;
        let fade = 1.0 - (line as f32 / 25.0).abs();
        for (from, to, own) in [
            (
                Vec3::new(x + away, 0.0, z - reach),
                Vec3::new(x + away, 0.0, z + reach),
                x + away,
            ),
            (
                Vec3::new(x - reach, 0.0, z + away),
                Vec3::new(x + reach, 0.0, z + away),
                z + away,
            ),
        ] {
            let bold = (own / cell).rem_euclid(10.0) < 0.5;
            let alpha = if bold { 70.0 } else { 30.0 } * fade;
            if let Some([a, b]) = lens.segment(from, to) {
                ui.draw.line(a, b, 1.0, with_alpha(Theme::text(), alpha as u8));
            }
        }
    }
}

fn buffer_chip(ui: &mut Ui, work: &mut Work, rect: Rect) {
    if work.buffer.is_empty() || work.flat {
        return;
    }
    let name = menu::buffer_name(work, work.buffer);
    let wide = ui.draw.width(&name, Theme::SIZE) + 52.0;
    let place = Rect::new(rect.center()[0] - wide * 0.5, rect.y + 12.0, wide, 28.0);
    ui.draw.fill(place, 14.0, with_alpha(Theme::panel(), 235));
    let mut inner = place.inset(12.0, 0.0);
    let close = inner.take_right(20.0);
    ui.draw.label(inner, &name, Theme::SIZE, Theme::text(), 0.0);
    let tip = menu::buffer_name(work, "");
    if ui.icon_button("buffer-close", close, Icon::Cross, thrust_ui::Tone::Quiet, &tip) {
        work.act(Act::Buffer(""));
    }
}

fn tools(ui: &mut Ui, work: &mut Work, rect: Rect) -> bool {
    let chosen = work.selected().is_some();
    let wide = if chosen { 196.0 } else { 100.0 } + if work.flat { 0.0 } else { 32.0 };
    let place = Rect::new(rect.x + 10.0, rect.y + 10.0, wide, 34.0);
    ui.draw.fill(place, 8.0, with_alpha(Theme::panel(), 220));
    let mut inner = place.inset(4.0, 4.0);
    for (icon, key, on, act) in [
        (Icon::Magnet, "set.snap", work.prefs.snap, Act::Snap),
        (Icon::Grid, "set.grid", work.prefs.grid, Act::Grid),
    ] {
        let tone = if on {
            thrust_ui::Tone::Main
        } else {
            thrust_ui::Tone::Quiet
        };
        if ui.icon_button(("tool", key), inner.take_left(28.0), icon, tone, work.t(key)) {
            work.act(act);
        }
        inner.take_left(4.0);
    }
    let quiet = thrust_ui::Tone::Quiet;
    let views = inner.take_left(28.0);
    if ui.icon_button("tool-views", views, Icon::Pin, quiet, work.t("view.tip")) {
        work.menu = Some(menu::views(work, [views.x, views.bottom() + 8.0]));
    }
    if !work.flat {
        inner.take_left(4.0);
        let place = inner.take_left(28.0);
        let tone = if work.buffer.is_empty() {
            quiet
        } else {
            thrust_ui::Tone::Main
        };
        if ui.icon_button("tool-buffers", place, Icon::Eye, tone, work.t("buffers")) {
            work.menu_at = [place.x, place.bottom() + 8.0];
            work.act(Act::Buffers);
        }
    }
    if chosen {
        for (icon, key, act) in [
            (Icon::Floor, "act.drop", Act::Drop),
            (Icon::Rows, "act.rows", Act::Rows),
            (Icon::Stack, "act.arrange", Act::Arranging),
        ] {
            inner.take_left(4.0);
            if ui.icon_button(("tool", key), inner.take_left(28.0), icon, quiet, work.t(key)) {
                work.menu_at = [place.right() - 32.0, place.bottom() + 4.0];
                work.act(act);
            }
        }
    }
    ui.over(place)
}

pub fn alone(ui: &mut Ui, work: &mut Work, flying: &Flying, delta: f32) {
    let mut whole = ui.screen;
    whole.h += BAR;
    show(ui, work, whole, flying, delta);
}

pub fn show(ui: &mut Ui, work: &mut Work, mut rect: Rect, flying: &Flying, delta: f32) {
    let bar = rect.take_bottom(BAR);
    let whole = rect;
    plane::settle(work);
    let part = |at: f32, from: f32, size: f32| ((at - from) / size.max(1.0)).clamp(0.0, 1.0);
    let [x, y] = ui.pointer.at;
    work.over_game = ui.over(rect);
    work.mouse = [part(x, rect.x, rect.w), part(y, rect.y, rect.h)];
    let boarded = work.is_board();
    if boarded {
        rect = board::frame(ui, work, rect);
    }
    let scale = ui.draw.scale;
    work.size = [rect.w, rect.h].map(|side| ((side * scale).round() as u32).max(64));
    let Some(view) = work.shown else {
        waiting(ui, work, rect);
        notice(ui, work, rect);
        transport(ui, work, bar);
        return;
    };
    ui.draw.push_clip(rect);
    ui.draw.picture(rect);
    if boarded {
        ui.draw.pop_clip();
        ui.draw.frame(rect.inset(-1.0, -1.0), 0.0, 1.0, Theme::edge());
        ui.draw.push_clip(whole);
        board::show(ui, work, rect);
        notice(ui, work, rect);
        ui.draw.pop_clip();
        transport(ui, work, bar);
        return;
    }
    buffer_chip(ui, work, rect);
    let graphs = graphs::show(ui, work, rect);
    let tools = graphs | (!work.through_game && tools(ui, work, rect));
    let tools = tools | rows::show(ui, work, rect);
    let tools = tools | (work.flat && tiling::brushes(ui, work, rect));
    let tools = tools | (!work.flat && ground::brushes(ui, work, rect));
    let lens = Lens::new(&view, rect);
    let tools = tools | (!work.flat && !work.through_game && sight::ball(ui, work, &lens, rect));
    let over = ui.over(rect) && !tools;
    if !work.flat {
        navigate(ui, work, over, flying, delta);
        if !work.through_game {
            sight::drag(ui, work, over);
        }
    } else if !work.through_game {
        plane::navigate(ui, work, rect, over);
    }
    if work.prefs.grid && !work.through_game {
        if work.flat {
            plane::grid(ui, work, &lens);
        } else {
            grid(ui, work, &lens);
        }
    }
    if work.flat && !work.through_game {
        plane::borders(ui, work, &lens);
    }
    let grasped = grasp::show(ui, work, &lens, rect);
    let usable = over && !ui.pointer.right && !work.captured && !grasped && !work.framing;
    let mark = if work.through_game {
        None
    } else {
        marks(ui, work, &lens, usable && work.grab.is_none())
    };
    rows::preview(ui, work, &lens);
    signals::draw(ui, work, &lens);
    let tugged = joints::show(ui, work, &lens, usable && work.grab.is_none());
    let tugged = tugged | corners::show(ui, work, &lens, usable && !tugged && work.grab.is_none());
    let usable = usable && !tugged;
    let busy = pieces::show(ui, work, rect, usable)
        || tiling::stroke(ui, work, &lens, usable)
        || ground::stroke(ui, work, &lens, usable, delta)
        || colliders::show(ui, work, &lens, usable)
        || gizmo::show(ui, work, &lens, usable)
        || grasped
        || tugged;
    let held = if tools {
        thrust_ui::Held::default()
    } else {
        ui.touch(id("viewport"), rect)
    };
    if work.through_game && work.playing {
        ui.offer_game(rect);
        work.glass = rect;
    } else if !tools {
        let shapes = work.framing || work.pointing.is_some();
        ui.offer_scene(rect, !busy && mark.is_none() && !shapes);
    }
    let framed = sight::frame(ui, work, &lens, held.down, rect);
    if framed {
    } else if held.started && work.through_game && work.playing {
        let buttons = work.status.get("buttons").and_then(Value::as_bool) == Some(true);
        work.captured = !work.flat && !buttons && !ui.uses_fingers();
    } else if held.started && !busy {
        ui.stop_typing();
        let more = ui.pointer.modifiers.shift || ui.pointer.modifiers.control;
        if !work.through_game && mark.is_none() && work.pointing.is_none() {
            work.boxing = Some(ui.pointer.at);
        }
        match mark {
            None if work.framing => {}
            Some(mark) if work.take_pointed(mark) => {}
            Some(mark) if more => work.select_more(mark),
            Some(mark) => work.select(mark),
            None => pick(ui, work, &lens, if more { "add" } else { "select" }),
        }
    }
    let hushed = work.hushed;
    work.hushed &= ui.pointer.right;
    if over && ui.right_clicked() && !hushed && !work.through_game {
        work.menu_at = ui.pointer.at;
        pick(ui, work, &lens, "menu");
    }
    if over && ui.right_clicked() && work.through_game && !work.playing && !work.captured {
        work.menu = Some(crate::offers::game(work, ui.pointer.at));
    }
    if let Some(cargo) = carry::accept(ui, work, rect, |_| true) {
        work.drop_at(cargo, lens.ray(ui.pointer.at));
    }
    if work.running && rect.h < ui.screen.h {
        let ink = if work.playing {
            Theme::live()
        } else {
            mix(Theme::live(), Theme::ground(), 0.5)
        };
        ui.draw.frame(rect, 0.0, 2.0, ink);
    }
    notice(ui, work, rect);
    ui.draw.pop_clip();
    transport(ui, work, bar);
}

use super::{Change, Deed, Sight, State, Version};
use crate::hollow;
use crate::menu::{Item, Menu, item};
use crate::work::{Act, Work};
use thrust_ui::{Color, Icon, Rect, Theme, Tone, Ui, id, with_alpha};

const ROW: f32 = 26.0;
const LINE: f32 = 17.0;

fn go(deed: Deed) -> Act {
    Act::Versions(deed)
}

fn ink(mark: char) -> Color {
    match mark {
        'A' => Theme::live(),
        'D' | 'U' => Theme::bad(),
        _ => Theme::warn(),
    }
}

fn wall(ui: &mut Ui, work: &mut Work, rect: Rect, key: &'static str, button: Option<(&'static str, Deed)>) {
    let marked = rect.h > 150.0;
    let tall = if marked { 84.0 + hollow::MARK } else { 84.0 };
    let mut rest = rect.middle(rect.w.min(620.0), tall);
    if marked {
        hollow::mark(ui, rest.take_top(hollow::MARK).center(), Icon::Link);
    }
    let text = work.t(key);
    ui.draw
        .label(rest.take_top(34.0), text, Theme::SIZE, Theme::soft(), 0.5);
    if let Some((name, deed)) = button {
        let name = work.t(name);
        let wide = ui.sign_width(name) + 20.0;
        let place = rest.take_top(36.0).middle(wide, 34.0);
        if ui.sign_button("versions-wall", place, Icon::Clock, name, Tone::Main) {
            work.act(go(deed));
        }
    }
}

fn top(ui: &mut Ui, work: &mut Work, state: &State, mut rest: Rect) {
    let name = format!("{}  ", state.branch);
    let wide = (ui.sign_width(&name) + 8.0).min(rest.w * 0.5);
    let place = rest.take_left(wide);
    if ui.sign_button("versions-branch", place, Icon::Link, &name, Tone::Plain) {
        let own = state.branches.iter().map(|name| Item {
            marked: *name == state.branch,
            ..item(name.clone(), "", go(Deed::Go(name.clone())))
        });
        let more = vec![item(work.t("versions.branch.new"), "", go(Deed::AskBranch))];
        let at = [place.x, place.bottom() + 3.0];
        work.menu = Some(Menu::new(at, 220.0, vec![own.collect(), more]));
    }
    if ui.over(place) && work.menu.is_none() {
        ui.tip = Some((place, work.t("versions.branch.tip").to_owned()));
    }
    rest.take_left(6.0);
    if state.home.is_empty() {
        let name = work.t("versions.home");
        let wide = ui.sign_width(name).min(rest.w);
        if ui.sign_button(
            "versions-home",
            rest.take_left(wide),
            Icon::Globe,
            name,
            Tone::Quiet,
        ) {
            work.act(go(Deed::AskHome));
        }
        return;
    }
    let ready = work.versions.busy == 0;
    let ups = if state.tracked {
        state.ahead
    } else {
        state.versions.len() as u32
    };
    for (icon, count, key, deed) in [
        (Icon::Down, state.behind, "versions.pull", Deed::Pull),
        (Icon::Up, ups, "versions.push", Deed::Push),
    ] {
        if matches!(deed, Deed::Pull) && !state.tracked {
            continue;
        }
        let name = if count > 0 {
            count.to_string()
        } else {
            String::new()
        };
        let place = rest.take_left(ui.sign_width(&name).max(34.0));
        rest.take_left(4.0);
        let tone = if count > 0 { Tone::Main } else { Tone::Quiet };
        if ui.sign_button(("versions-far", key), place, icon, &name, tone) && ready {
            work.act(go(deed));
        }
        if ui.over(place) {
            ui.tip = Some((place, format!("{}\n{}", work.t(key), state.home)));
        }
    }
    let place = rest.take_left(30.0);
    let tip = work.t("versions.home.change");
    if ui.icon_button("versions-address", place, Icon::Globe, Tone::Quiet, tip) {
        work.act(go(Deed::AskHome));
    }
}

fn person(ui: &mut Ui, work: &mut Work, rest: &mut Rect) {
    let text = work.t("versions.person");
    ui.draw
        .label(rest.take_top(24.0), text, Theme::SMALL, Theme::soft(), 0.0);
    let hints = [work.t("versions.person.name"), work.t("versions.person.mail")];
    for (index, hint) in hints.into_iter().enumerate() {
        let place = rest.take_top(28.0);
        rest.take_top(6.0);
        let known = work.versions.forms.person[index].clone();
        if let Some(next) = ui.text_field(("versions-person", index), place, &known, hint) {
            work.versions.forms.person[index] = next;
        }
    }
    let [name, mail] = work.versions.forms.person.clone();
    let ready = !name.trim().is_empty() && mail.contains('@');
    let tone = if ready { Tone::Main } else { Tone::Quiet };
    let words = work.t("versions.person.keep");
    if ui.button("versions-person-keep", rest.take_top(30.0), words, tone) && ready {
        work.act(go(Deed::Name(name.trim().into(), mail.trim().into())));
    }
}

fn keep(ui: &mut Ui, work: &mut Work, state: &State, rest: &mut Rect) {
    let mut line = rest.take_top(30.0);
    rest.take_top(6.0);
    let name = work.t("versions.keep");
    let wide = ui.sign_width(name);
    let button = line.take_right(wide.min(line.w * 0.5));
    line.take_right(6.0);
    let known = work.versions.forms.message.clone();
    let hint = work.t("versions.message");
    if let Some(next) = ui.text_field("versions-message", line, &known, hint) {
        work.versions.forms.message = next;
    }
    let typed = ui.typed_in("versions-message");
    let text = typed.unwrap_or(&work.versions.forms.message).trim().to_owned();
    let ready = !text.is_empty() && !state.changes.is_empty() && work.versions.busy == 0;
    let tone = if ready { Tone::Main } else { Tone::Plain };
    if ui.sign_button("versions-keep", button, Icon::Check, name, tone) {
        if ready {
            ui.stop_typing();
            work.act(go(Deed::Keep(text)));
        } else if !state.changes.is_empty() {
            ui.focus("versions-message", &known);
        }
    }
    if ui.over(button) {
        ui.tip = Some((button, work.t("versions.keep.tip").to_owned()));
    }
}

pub fn menu(work: &Work, at: [f32; 2], sight: &Sight, mark: char) -> Menu {
    let own = |key: &'static str, deed: Deed| item(work.t(key), "", go(deed));
    let mut items = vec![own("versions.show", Deed::Show(sight.clone()))];
    match sight {
        Sight::File(path) if mark != 'A' => {
            items.push(own(
                "versions.discard",
                Deed::Ask(Box::new(Deed::Discard(path.clone()))),
            ));
        }
        Sight::File(_) => {}
        Sight::Version(hash) => {
            items.push(own(
                "versions.restore",
                Deed::Ask(Box::new(Deed::Restore(hash.clone()))),
            ));
        }
    }
    Menu::new(at, 240.0, vec![items])
}

fn row(ui: &mut Ui, work: &mut Work, place: Rect, sight: &Sight, mark: char) -> bool {
    let held = ui.touch(id(("versions-row", format!("{sight:?}"))), place);
    let chosen = work.versions.sight.as_ref() == Some(sight);
    if chosen {
        ui.draw.fill(place, 4.0, with_alpha(Theme::accent(), 46));
    } else if held.over {
        ui.draw.fill(place, 4.0, Theme::raised());
    }
    if held.clicked && !chosen {
        work.act(go(Deed::Show(sight.clone())));
    }
    if ui.over(place) && ui.right_clicked() {
        work.menu = Some(menu(work, ui.pointer.at, sight, mark));
    }
    held.over
}

fn changes(ui: &mut Ui, work: &mut Work, changes: &[Change], rest: Rect) {
    if changes.is_empty() {
        let mut rest = rest;
        let text = work.t("versions.clean");
        ui.draw
            .label(rest.take_top(30.0), text, Theme::SMALL, Theme::faint(), 0.0);
        return;
    }
    let offset = ui.scroll("versions-changes", rest, changes.len() as f32 * ROW);
    ui.draw.push_clip(rest);
    let first = (offset / ROW) as usize;
    let seen = (rest.h / ROW) as usize + 2;
    for (index, change) in changes.iter().enumerate().skip(first).take(seen) {
        let place = Rect::new(
            rest.x,
            rest.y + index as f32 * ROW - offset,
            rest.w - 8.0,
            ROW - 2.0,
        );
        let sight = Sight::File(change.path.clone());
        let over = row(ui, work, place, &sight, change.mark);
        let mut line = place.inset(8.0, 0.0);
        let sign = line.take_left(18.0);
        ui.draw.label(
            sign,
            &change.mark.to_string(),
            Theme::SMALL,
            ink(change.mark),
            0.0,
        );
        let name = change.path.rsplit('/').next().unwrap_or(&change.path);
        let wide = ui.draw.width(name, Theme::SMALL) + 10.0;
        ui.draw
            .label(line.take_left(wide), name, Theme::SMALL, Theme::text(), 0.0);
        let folder = change.path.strip_suffix(name).unwrap_or_default();
        ui.draw
            .label(line, folder.trim_end_matches('/'), 11.0, Theme::faint(), 0.0);
        if over {
            let mark = work.word("versions.mark", &change.mark.to_string());
            ui.tip = Some((place, format!("{}\n{mark}", change.path)));
        }
    }
    ui.draw.pop_clip();
}

fn versions(ui: &mut Ui, work: &mut Work, versions: &[Version], mut rest: Rect) {
    let title = work.t("versions.list");
    ui.draw
        .label(rest.take_top(30.0), title, Theme::SMALL, Theme::soft(), 0.0);
    if versions.is_empty() {
        let text = work.t("versions.none");
        ui.draw
            .label(rest.take_top(30.0), text, Theme::SMALL, Theme::faint(), 0.0);
        return;
    }
    let height = 40.0;
    let offset = ui.scroll("versions-list", rest, versions.len() as f32 * height);
    ui.draw.push_clip(rest);
    let first = (offset / height) as usize;
    let seen = (rest.h / height) as usize + 2;
    for (index, version) in versions.iter().enumerate().skip(first).take(seen) {
        let y = rest.y + index as f32 * height - offset;
        let place = Rect::new(rest.x, y, rest.w - 8.0, height - 2.0);
        let sight = Sight::Version(version.hash.clone());
        let over = row(ui, work, place, &sight, 'V');
        let mut inner = place.inset(8.0, 3.0);
        if over {
            let undo = inner.take_right(28.0).middle(26.0, 26.0);
            let tip = work.t("versions.restore");
            if ui.icon_button(("versions-back", index), undo, Icon::Undo, Tone::Plain, tip) {
                let deed = Deed::Restore(version.hash.clone());
                work.act(go(Deed::Ask(Box::new(deed))));
            }
        }
        ui.draw
            .label(inner.take_top(17.0), &version.text, 13.0, Theme::text(), 0.0);
        let about = format!("{}  ·  {}", version.time, version.person);
        ui.draw.label(inner, &about, 11.0, Theme::faint(), 0.0);
    }
    ui.draw.pop_clip();
}

fn details(ui: &mut Ui, work: &Work, rect: Rect) {
    ui.draw.fill(rect, Theme::RADIUS, Theme::field());
    let inner = rect.inset(10.0, 6.0);
    let lines = &work.versions.lines;
    if lines.is_empty() {
        let text = work.t("versions.pick");
        ui.draw.label(inner, text, Theme::SMALL, Theme::faint(), 0.5);
        return;
    }
    let offset = ui.scroll("versions-lines", inner, lines.len() as f32 * LINE);
    ui.draw.push_clip(inner);
    let first = (offset / LINE) as usize;
    let seen = (inner.h / LINE) as usize + 2;
    for (index, line) in lines.iter().enumerate().skip(first).take(seen) {
        let y = inner.y + index as f32 * LINE - offset;
        let color = match line.as_bytes() {
            [b'+', b'+', b'+', ..] | [b'-', b'-', b'-', ..] => Theme::soft(),
            [b'+', ..] => Theme::live(),
            [b'-', ..] => Theme::bad(),
            [b'@', b'@', ..] => Theme::accent(),
            _ => Theme::soft(),
        };
        if matches!(line.as_bytes(), [b'+' | b'-', ..]) {
            let ground = Rect::new(inner.x, y, inner.w, LINE);
            ui.draw.fill(ground, 0.0, with_alpha(color, 18));
        }
        ui.draw.code(line, [inner.x + 4.0, y + 13.0], 12.0, color);
    }
    ui.draw.pop_clip();
}

fn form(ui: &mut Ui, work: &mut Work, rest: &mut Rect) -> bool {
    let forms = &work.versions.forms;
    let (key, known, is_branch) = match (&forms.branch, &forms.home) {
        (Some(name), _) => ("versions.branch.name", name.clone(), true),
        (_, Some(home)) => ("versions.home.address", home.clone(), false),
        _ => return false,
    };
    ui.draw
        .label(rest.take_top(24.0), work.t(key), Theme::SMALL, Theme::soft(), 0.0);
    let place = rest.take_top(30.0);
    let hint = if is_branch {
        ""
    } else {
        "https://github.com/me/game.git"
    };
    if let Some(next) = ui.text_field("versions-form", place, &known, hint) {
        let slot = if is_branch {
            &mut work.versions.forms.branch
        } else {
            &mut work.versions.forms.home
        };
        *slot = Some(next);
    }
    rest.take_top(8.0);
    let mut line = rest.take_top(30.0);
    let half = (line.w - 6.0) * 0.5;
    let forms = &mut work.versions.forms;
    let text = if is_branch { &forms.branch } else { &forms.home };
    let text = text.clone().unwrap_or_default().trim().to_owned();
    let (keep, cancel) = (work.t("versions.ok"), work.t("versions.cancel"));
    let kept = ui.button("versions-form-keep", line.take_left(half), keep, Tone::Main) && !text.is_empty();
    line.take_left(6.0);
    let left = ui.button("versions-form-leave", line, cancel, Tone::Plain);
    if kept || left {
        ui.stop_typing();
        (work.versions.forms.branch, work.versions.forms.home) = (None, None);
    }
    if kept {
        let deed = if is_branch {
            Deed::Branch(text)
        } else {
            Deed::Home(text)
        };
        work.act(go(deed));
    }
    true
}

pub fn show(ui: &mut Ui, work: &mut Work, rect: Rect) {
    work.versions.seen = work.now;
    if !work.trusted {
        let button = Some(("trust.open", Deed::Trust));
        return wall(ui, work, rect, "versions.trust", button);
    }
    let Some(state) = work.versions.state.take() else {
        return wall(ui, work, rect, "versions.looking", None);
    };
    if state.missing {
        wall(ui, work, rect, "versions.missing", None);
    } else if !state.here {
        let button = Some(("versions.start", Deed::Start));
        wall(ui, work, rect, "versions.absent", button);
    } else {
        let mut rest = rect;
        let own = (rest.w * 0.34).clamp(230.0, 420.0);
        let mut left = rest.take_left(own);
        rest.take_left(14.0);
        top(ui, work, &state, left.take_top(30.0));
        left.take_top(6.0);
        if !form(ui, work, &mut left) {
            if state.named {
                keep(ui, work, &state, &mut left);
                changes(ui, work, &state.changes, left);
            } else {
                person(ui, work, &mut left);
            }
        }
        let wide = if rest.w > 560.0 { rest.w * 0.42 } else { rest.w };
        versions(ui, work, &state.versions, rest.take_left(wide));
        rest.take_left(14.0);
        if rest.w > 160.0 {
            details(ui, work, rest);
        }
    }
    if work.versions.state.is_none() {
        work.versions.state = Some(state);
    }
}

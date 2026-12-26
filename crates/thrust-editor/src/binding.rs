use crate::settings::Form;
use crate::work::{Mood, Work};
use serde_json::Value;
use thrust_platform::{Button, Input, Key};
use thrust_play::reflect::Reflect;
use thrust_play::{Bind, Binds, KEYS, PADS, USUAL};
use thrust_ui::{Icon, Rect, Theme, Tone, Typed};

const LINE: f32 = 36.0;
const MOST_KEYS: usize = 6;

pub struct Watch {
    keys: Vec<(Key, &'static str)>,
    pads: Vec<(Button, &'static str)>,
}

impl Default for Watch {
    fn default() -> Self {
        let keys = KEYS.iter();
        let pads = PADS.iter();
        Self {
            keys: keys
                .filter_map(|name| Some((Key::from_name(name)?, *name)))
                .collect(),
            pads: pads
                .filter_map(|name| Some((Button::from_name(name)?, *name)))
                .collect(),
        }
    }
}

impl Watch {
    pub fn down(&self, input: &Input) -> Vec<&'static str> {
        let pad = input.any_gamepad();
        let keys = self.keys.iter().filter(|(key, _)| input.held(*key));
        let pads = self.pads.iter().filter(|(button, _)| pad.held(*button));
        let keys = keys.map(|(_, name)| *name);
        keys.chain(pads.map(|(_, name)| *name)).collect()
    }
}

pub fn keys_of(held: u32) -> Vec<&'static str> {
    let own = USUAL
        .iter()
        .filter(|(button, ..)| held & 1 << *button as u32 != 0);
    own.map(|(_, _, keys)| keys[0]).collect()
}

fn is_taken(names: &[String], place: usize, name: &str) -> bool {
    let wanted = name.trim().to_lowercase();
    let others = names.iter().enumerate().filter(|(other, _)| *other != place);
    others
        .into_iter()
        .any(|(_, other)| other.trim().to_lowercase() == wanted)
}

fn own_rows(binds: &Binds) -> Vec<Value> {
    let usual = Binds::default();
    let own = binds.list.iter().enumerate();
    let own = own.filter(|(place, bind)| usual.list.get(*place) != Some(bind));
    own.map(|(_, bind)| bind.show()).collect()
}

impl Work {
    pub fn binds(&self) -> Binds {
        let rows = self.project.settings.get("keys").and_then(Value::as_array);
        let rows = rows.into_iter().flatten().filter_map(|row| Bind::parse(row).ok());
        Binds::new(&rows.collect::<Vec<_>>())
    }

    fn keep_binds(&mut self, binds: &Binds) {
        self.set_project("keys", own_rows(binds).into());
    }

    pub fn catch_key(&mut self, down: &[&'static str]) {
        let fresh = down.iter().find(|key| !self.last_down.contains(key)).copied();
        self.last_down = down.to_vec();
        let Some(place) = self.catching else { return };
        if self.settings != Some(crate::settings::Page::Keys) {
            self.catching = None;
        } else if let Some(key) = fresh {
            self.catching = None;
            let mut binds = self.binds();
            let own = binds.list.get_mut(place);
            if key == "Escape" && place != thrust_play::Button::Cancel as usize {
                return;
            }
            if let Some(own) =
                own.filter(|own| own.keys.len() < MOST_KEYS && !own.keys.iter().any(|known| known == key))
            {
                own.keys.push(key.to_owned());
                self.keep_binds(&binds);
            }
        }
    }
}

pub fn page(form: &mut Form, work: &mut Work) {
    let mut binds = work.binds();
    let usual = Binds::default();
    let mut changed = false;
    form.head(Icon::Button, work.t("set.keys.title"));
    form.note(work.t("set.keys.hint"));
    let foot = form.rest.take_bottom(LINE);
    let rest = form.rest;
    let ui = &mut *form.ui;
    let content = binds.list.len() as f32 * LINE;
    let offset = ui.scroll("binds", rest, content);
    ui.draw.push_clip(rest);
    let mut gone = None;
    let names: Vec<_> = binds.list.iter().map(|bind| bind.name.clone()).collect();
    for (place, bind) in binds.list.iter_mut().enumerate() {
        let y = rest.y - offset + place as f32 * LINE;
        let mut row = Rect::new(rest.x, y, rest.w - 10.0, LINE).inset(0.0, 3.0);
        if row.bottom() < rest.y || row.y > rest.bottom() {
            continue;
        }
        let own = usual.list.get(place);
        let label = row.take_left(170.0);
        if own.is_some() {
            let title = work.word("action", &bind.name);
            ui.draw.label(label, &title, Theme::SIZE, Theme::soft(), 0.0);
        } else if let Some(name) = ui.text_field(("bind", place), label, &bind.name, "")
            && !name.trim().is_empty()
        {
            if is_taken(&names, place, &name) {
                work.tell(work.t("set.keys.taken"), Mood::Bad);
            } else {
                name.trim().clone_into(&mut bind.name);
                changed = true;
            }
        }
        row.take_left(10.0);
        let end = row.take_right(28.0);
        if own.is_none() {
            let tip = work.t("set.keys.delete");
            if ui.icon_button(("unbind", place), end, Icon::Trash, Tone::Quiet, tip) {
                gone = Some(place);
            }
        } else if own != Some(&*bind) {
            let tip = work.t("set.keys.usual");
            if ui.icon_button(("usual", place), end, Icon::Undo, Tone::Quiet, tip)
                && let Some(own) = own
            {
                *bind = own.clone();
                changed = true;
            }
        }
        let mut dropped = None;
        for (index, key) in bind.keys.iter().enumerate() {
            let title = work.word("key", key);
            let wide = ui.draw.width(&title, Theme::SIZE) + 30.0;
            let chip = row.take_left(wide);
            row.take_left(5.0);
            let held = ui.touch(thrust_ui::id(("bound", place, index)), chip);
            ui.draw.fill(
                chip,
                Theme::RADIUS,
                if held.over {
                    Theme::hover()
                } else {
                    Theme::raised()
                },
            );
            let mut inner = chip.inset(8.0, 0.0);
            let cross = inner.take_right(10.0);
            let ink = if held.over { Theme::text() } else { Theme::faint() };
            ui.icon(Icon::Cross, cross.center(), 8.0, ink);
            ui.draw.label(inner, &title, Theme::SIZE, Theme::text(), 0.0);
            ui.tooltip(held, chip, work.t("set.keys.drop"));
            if held.clicked && work.catching.is_none() {
                dropped = Some(index);
            }
        }
        if let Some(index) = dropped {
            bind.keys.remove(index);
            changed = true;
        }
        if work.catching == Some(place) {
            ui.draw
                .label(row, work.t("set.keys.press"), Theme::SIZE, Theme::accent(), 0.0);
        } else if bind.keys.len() < MOST_KEYS {
            let tip = work.t("set.keys.more");
            let plus = row.take_left(28.0);
            if ui.icon_button(("bind-more", place), plus, Icon::Plus, Tone::Quiet, tip) {
                work.catching = Some(place);
            }
        }
    }
    ui.draw.pop_clip();
    let wide = ui.sign_width(work.t("set.keys.add"));
    let mut foot = foot.inset(0.0, 3.0);
    if ui.sign_button(
        "bind-add",
        foot.take_left(wide),
        Icon::Plus,
        work.t("set.keys.add"),
        Tone::Plain,
    ) && binds.list.len() < thrust_play::Button::Click as usize
    {
        let mut number = 1;
        let title = work.t("set.keys.new");
        let mut name = title.to_owned();
        while is_taken(&names, usize::MAX, &name) {
            number += 1;
            name = format!("{title} {number}");
        }
        binds.list.push(Bind {
            name,
            keys: Vec::new(),
        });
        ui.scroll_to("binds", content);
        changed = true;
    }
    if let Some(place) = gone {
        binds.list.remove(place);
        changed = true;
    }
    if work.catching.is_some() {
        ui.take(Typed::Escape);
    }
    if changed {
        work.keep_binds(&binds);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_name_belongs_to_one_action() {
        let names = ["Jump", "Dash"].map(str::to_owned);
        assert!(is_taken(&names, 1, " jump ") && !is_taken(&names, 1, "dash"));
        assert!(!is_taken(&names, 1, "Dive"));
    }

    #[test]
    fn only_what_differs_is_written() {
        let mut binds = Binds::default();
        assert!(own_rows(&binds).is_empty());
        binds.list[4].keys = vec!["J".into()];
        binds.list.push(Bind {
            name: "Dash".into(),
            keys: vec!["Q".into()],
        });
        let rows = own_rows(&binds);
        assert_eq!(
            rows,
            [
                json!({ "name": "Jump", "keys": ["J"] }),
                json!({ "name": "Dash", "keys": ["Q"] })
            ]
        );
        assert_eq!(keys_of(0b1_0001), ["W", "Space"]);
        assert_eq!(Watch::default().keys.len(), KEYS.len());
    }
}

use crate::library::Cargo;
use crate::work::{Act, Aim, Mood, Work};
use serde_json::json;
use thrust_ui::{Cursor, Held, Icon, Rect, Theme, Ui, with_alpha};

pub fn start(ui: &Ui, work: &mut Work, held: Held, cargo: impl FnOnce() -> (Cargo, String)) {
    if held.down && ui.travelled() && work.cargo.is_none() {
        work.cargo = Some(cargo());
    }
}

pub fn accept(ui: &mut Ui, work: &mut Work, rect: Rect, fits: impl Fn(&Cargo) -> bool) -> Option<Cargo> {
    let wanted = work.cargo.as_ref().is_some_and(|(cargo, _)| fits(cargo));
    if !wanted || !ui.over(rect) {
        return None;
    }
    ui.draw.fill(rect, Theme::RADIUS, with_alpha(Theme::accent(), 34));
    ui.draw.frame(rect, Theme::RADIUS, 1.5, Theme::accent());
    work.aimed = true;
    if ui.pointer.down {
        return None;
    }
    work.cargo.take().map(|(cargo, _)| cargo)
}

pub fn finish(ui: &mut Ui, work: &mut Work) {
    let aimed = std::mem::take(&mut work.aimed);
    let Some((_, name)) = &work.cargo else { return };
    if !ui.pointer.down {
        work.cargo = None;
        return;
    }
    let [x, y] = ui.pointer.at;
    let plus = if aimed && !thrust_ui::drops::CURSORS {
        18.0
    } else {
        0.0
    };
    if aimed {
        ui.cursor = Cursor::Plus;
    }
    let wide = ui.draw.width(name, Theme::SMALL) + 20.0 + plus;
    let mut place = Rect::new(x + 12.0, y + 8.0, wide, 24.0);
    let ink = if aimed { Theme::accent() } else { Theme::hover() };
    let was = ui.draw.lift(true);
    ui.draw.push_clip(ui.screen);
    ui.draw.fill(place, 12.0, with_alpha(Theme::panel(), 235));
    ui.draw.frame(place, 12.0, 1.0, ink);
    if plus > 0.0 {
        let sign = place.take_left(plus + 6.0);
        ui.icon(Icon::Plus, sign.center(), 14.0, Theme::accent());
    }
    ui.draw.label(place, name, Theme::SMALL, Theme::text(), 0.5);
    ui.draw.pop_clip();
    ui.draw.lift(was);
}

pub fn fits_field(part: &str, field: &str, cargo: &Cargo) -> bool {
    match (part, field) {
        ("Look", "model") => matches!(cargo, Cargo::Model(_)),
        ("Picture", "snow_material") => matches!(cargo, Cargo::Material(_)),
        ("Look", "material") => matches!(cargo, Cargo::Material(_) | Cargo::Set(_)),
        ("Look", "texture")
        | ("Material", "texture" | "normal" | "arm" | "height")
        | ("Sprite" | "Tiles" | "Lens", "picture") => {
            matches!(cargo, Cargo::Texture(_))
        }
        ("Bar", "picture") => matches!(cargo, Cargo::Texture(_)),
        ("Feel", field) if field.ends_with("_picture") => matches!(cargo, Cargo::Texture(_)),
        ("Feel", field) if field.ends_with("_sound") => matches!(cargo, Cargo::Sound(_)),
        (crate::plans::PART, "plan") => crate::plans::is_plan(cargo),
        ("Sound", "file") => matches!(cargo, Cargo::Sound(_)),
        ("Screen", "file") => matches!(cargo, Cargo::Film(_)),
        ("Scan", "file") => matches!(cargo, Cargo::Scan(_)),
        ("Picture", "sky") => matches!(cargo, Cargo::Sky(_)),
        _ if crate::refs::is_named(part, field) => matches!(cargo, Cargo::Thing(_)),
        ("Signals", field) if field.ends_with(".to") => matches!(cargo, Cargo::Thing(_)),
        ("Signals", field) if field.ends_with(".what") => matches!(cargo, Cargo::Sound(_) | Cargo::Scene(_)),
        ("Signals", _) => false,
        _ if field.contains("color") => matches!(cargo, Cargo::Color(_)),
        _ => false,
    }
}

pub fn word_for_code(cargo: &Cargo) -> Option<String> {
    Some(match cargo {
        Cargo::Model(path)
        | Cargo::Texture(path)
        | Cargo::Sound(path)
        | Cargo::Sky(path)
        | Cargo::Scan(path)
        | Cargo::Film(path) => {
            format!("{path:?}")
        }
        Cargo::Material(name) | Cargo::Scene(name) => format!("{name:?}"),
        Cargo::Part(name) => name.clone(),
        Cargo::Color([red, green, blue]) => format!("Vec3::new({red:?}, {green:?}, {blue:?})"),
        _ => return None,
    })
}

impl Work {
    pub fn fits_thing(&self, cargo: &Cargo) -> bool {
        match cargo {
            Cargo::Library(_)
            | Cargo::Files(_)
            | Cargo::Model(_)
            | Cargo::Prefab(_)
            | Cargo::Scan(_)
            | Cargo::Film(_) => true,
            Cargo::Texture(_) | Cargo::Set(_) | Cargo::Material(_) | Cargo::Mind(_) => true,
            Cargo::Sound(_) | Cargo::Part(_) | Cargo::Limb(..) | Cargo::Color(_) | Cargo::Wire(..) => true,
            Cargo::Sky(_) | Cargo::Scene(_) | Cargo::Thing(_) | Cargo::Folder(_) | Cargo::Chart(..) => false,
        }
    }

    pub fn give_thing(&mut self, id: u32, cargo: Cargo) {
        match cargo {
            Cargo::Library(_) | Cargo::Files(_) => self.fetch(cargo, Aim::Thing(id)),
            Cargo::Model(_) | Cargo::Prefab(_) | Cargo::Scan(_) => {
                self.put_cargo(cargo, Some(thrust_core::math::Vec3::ZERO));
                let fresh = self.chosen();
                self.put_inside(&fresh, id);
            }
            Cargo::Film(_) => {
                self.put_cargo(cargo, Some(self.still(id).translation.into()));
                for fresh in self.chosen() {
                    self.reorder(fresh, None, id);
                }
            }
            Cargo::Sound(path) => {
                self.select(id);
                self.act(Act::AddPart("Sound".into()));
                self.set_field(id, "Sound", "file", path.into(), "");
            }
            Cargo::Mind(path) => crate::plans::drop_on(self, id, &path),
            Cargo::Wire(from, index) => self.wire(from, Some(index), id),
            Cargo::Limb(from, part) => self.move_limb(from, &part, id, self.copying),
            Cargo::Color(color) => {
                self.set_field(id, "Look", "color", json!(color), "");
            }
            cargo => {
                self.select(id);
                self.put_cargo(cargo, None);
            }
        }
    }

    pub fn fetch(&mut self, cargo: Cargo, aim: Aim) {
        let assets = self.project.places.home("assets");
        match cargo {
            Cargo::Library(index) => self.library.take(index, &assets, aim),
            Cargo::Files(files) => {
                let scripts = self.project.places.home("scripts");
                let places = &self.project.places;
                let mixed = places.room(&self.folder).is_none() && !self.folder.is_empty();
                let fits = aim == Aim::Nowhere && (mixed || self.is_goods(&self.folder));
                let own = fits.then(|| places.id_at("assets", &self.folder));
                let own = own.unwrap_or_default();
                let scripts = if mixed && fits {
                    self.project.root.join(&self.folder)
                } else {
                    scripts
                };
                let _ = std::fs::create_dir_all(&assets);
                self.library.import(files, [&assets, &scripts], own, aim);
            }
            _ => {}
        }
    }

    pub fn arrive(&mut self, cargo: Cargo, aim: Aim) {
        match aim {
            Aim::Spot(at) => self.put_cargo(cargo, at.map(thrust_core::math::Vec3::from)),
            Aim::Thing(id) => self.give_thing(id, cargo),
            Aim::Drop(id, _)
                if id != 0
                    && !matches!(cargo, Cargo::Model(_) | Cargo::Chart(..))
                    && !(self.flat && matches!(cargo, Cargo::Texture(_))) =>
            {
                self.give_thing(id, cargo)
            }
            Aim::Drop(_, at) => self.put_cargo(cargo, at.map(thrust_core::math::Vec3::from)),
            Aim::Field(part, field) => self.give_field(&part, &field, cargo),
            Aim::Nowhere if matches!(cargo, Cargo::Chart(..)) => self.put_cargo(cargo, None),
            Aim::Nowhere => {
                let text = self.t("drop.brought");
                self.tell(text, Mood::Good);
            }
        }
    }

    pub fn give_field(&mut self, part: &str, field: &str, cargo: Cargo) {
        let value = match cargo {
            Cargo::Library(_) | Cargo::Files(_) => {
                return self.fetch(cargo, Aim::Field(part.into(), field.into()));
            }
            Cargo::Set(name) if part == "Material" => format!("textures/{name}/albedo.jpg").into(),
            Cargo::Set(_) => return self.put_cargo(cargo, None),
            Cargo::Model(path)
            | Cargo::Texture(path)
            | Cargo::Sound(path)
            | Cargo::Sky(path)
            | Cargo::Scan(path)
            | Cargo::Film(path) => path.into(),
            Cargo::Material(name) | Cargo::Scene(name) => name.into(),
            Cargo::Color(color) => json!(color),
            Cargo::Mind(path) => match self.first_plan(&path) {
                Some(plan) => plan.name.clone().into(),
                None => return self.tell(self.t("mind.empty"), Mood::Bad),
            },
            Cargo::Thing(id) => return self.point_at(part, field, id),
            _ => return,
        };
        self.change(part, field, value, false);
    }

    pub fn put_inside(&mut self, ids: &[u32], parent: u32) {
        let ids = ids.to_vec();
        self.edit("", |state| {
            for id in ids {
                state.change(id, |thing| thing.parent = parent);
            }
        });
    }

    pub fn reorder(&mut self, id: u32, before: Option<u32>, parent: u32) {
        if self.document.state.family(id).contains(&parent) {
            return;
        }
        let (above, own) = (self.still(parent), self.still(id));
        let moved = self
            .document
            .state
            .find(id)
            .is_some_and(|thing| thing.parent != parent);
        let above = if parent == 0 {
            thrust_core::math::Affine3A::IDENTITY
        } else {
            above
        };
        self.edit("", |state| {
            let Some(from) = state.things.iter().position(|thing| thing.id == id) else {
                return;
            };
            let thing = state.things.remove(from);
            let to = before.and_then(|before| state.things.iter().position(|thing| thing.id == before));
            state.things.insert(to.unwrap_or(state.things.len()), thing);
            if moved {
                state.change(id, |thing| {
                    thing.parent = parent;
                    if thing.parts.contains_key("Place") {
                        thing
                            .parts
                            .insert("Place".into(), crate::edits::place_in(&above, &own));
                    }
                });
            }
        });
        if self.has_part(parent, "Rows") {
            let inside = self.document.state.things.iter();
            let ids: Vec<_> = inside
                .filter(|thing| thing.parent == parent)
                .map(|thing| thing.id)
                .collect();
            self.order_list(parent, &ids, "");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cargo_goes_only_where_it_fits() {
        let texture = Cargo::Texture("textures/a.png".into());
        assert!(fits_field("Material", "normal", &texture) && !fits_field("Look", "model", &texture));
        assert!(fits_field("Lamp", "color", &Cargo::Color([1.0; 3])));
        assert_eq!(word_for_code(&texture).unwrap(), "\"textures/a.png\"");
        assert!(word_for_code(&Cargo::Thing(1)).is_none());
    }
}

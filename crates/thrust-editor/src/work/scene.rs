use super::*;

impl Work {
    pub(super) fn watch(&mut self) {
        let id = if self.away { 0 } else { self.selection };
        self.say(json!({ "do": "watch", "id": id, "also": self.also }));
    }

    pub fn select(&mut self, id: u32) {
        self.choose(vec![id]);
    }

    pub fn choose(&mut self, ids: Vec<u32>) {
        let mut ids = ids.into_iter();
        self.material = None;
        let (first, also) = (ids.next().unwrap_or(0), ids.collect::<Vec<_>>());
        if self.selection != first {
            self.live = Value::Null;
        } else if self.also == also {
            return;
        }
        (self.selection, self.also) = (first, also);
        self.unfold(first);
        self.watch();
    }

    pub fn select_more(&mut self, id: u32) {
        let mut ids = self.chosen();
        match ids.iter().position(|known| *known == id) {
            Some(place) => {
                ids.remove(place);
            }
            None if id != 0 => ids.insert(0, id),
            None => return,
        }
        self.choose(ids);
    }

    pub fn is_chosen(&self, id: u32) -> bool {
        self.selection == id || self.also.contains(&id)
    }

    pub fn change(&mut self, part: &str, field: &str, value: Value, merge: bool) {
        let key = if merge {
            format!("{} {part} {field}", self.selection)
        } else {
            String::new()
        };
        if part == "Shader" {
            return self.turn_dial(field, value, &key);
        }
        if let Some(part) = crate::signals::listed(part).filter(|_| field != "list") {
            return self.change_listed(part, field, value, &key);
        }
        if part == crate::traits::PART {
            let material = self.material_value().unwrap_or_default();
            let list = crate::traits::switched(&material, field, value.as_bool() == Some(true));
            return self.change_material("traits", list, &key);
        }
        if part == "Material" {
            return self.change_material(field, value, &key);
        }
        if self.selection == 0 {
            return self.set_world(part, field, value, &key);
        }
        let ids: Vec<_> = self
            .chosen()
            .into_iter()
            .filter(|id| self.has_part(*id, part))
            .collect();
        self.set_fields(&ids, part, field, &value, &key);
    }

    pub fn selected(&self) -> Option<&Arc<Thing>> {
        self.document.state.find(self.selection)
    }

    pub fn live_part(&self, id: u32, part: &str) -> Option<&Value> {
        let own = self.running && number(&self.live, "id") as u32 == id;
        self.live.get("parts").filter(|_| own)?.get(part)
    }

    pub fn live_world(&self, name: &str) -> Option<&Value> {
        self.live.get("world").filter(|_| self.running)?.get(name)
    }

    pub fn part(&self, id: u32, part: &str) -> Option<Value> {
        if let Some(value) = self.live_part(id, part) {
            return Some(value.clone());
        }
        if part == "Place"
            && let Some(place) = self.reel.posed.get(&id)
        {
            return Some(place.clone());
        }
        let value = self.document.state.find(id)?.parts.get(part).cloned();
        value.map(|value| self.lit(id, part, value))
    }

    pub fn set_field(&mut self, id: u32, part: &str, field: &str, value: Value, merge: &str) {
        self.set_fields(&[id], part, field, &value, merge);
    }

    pub fn set_fields(&mut self, ids: &[u32], part: &str, field: &str, value: &Value, merge: &str) {
        if part == "Place" && ids.iter().any(|id| self.is_posed(*id)) {
            let (posed, ids): (Vec<_>, Vec<_>) = ids.iter().partition(|id| self.is_posed(**id));
            for id in posed {
                let mut place = self.part(id, "Place").unwrap_or_default();
                if field.is_empty() {
                    place = value.clone();
                } else {
                    place[field] = value.clone();
                }
                self.record(id, &place, merge);
            }
            if !ids.is_empty() {
                self.set_fields(&ids, part, field, value, merge);
            }
            return;
        }
        if ids.iter().any(|id| self.is_lit(*id, part, field)) {
            let touched = |id: &u32| !self.retouch(*id, part, field, value, merge);
            let rest: Vec<_> = ids.iter().copied().filter(touched).collect();
            if !rest.is_empty() {
                self.set_fields(&rest, part, field, value, merge);
            }
            return;
        }
        if self.running && !self.away {
            let parts = if field.is_empty() {
                json!({ part: value })
            } else {
                json!({ part: { field: value } })
            };
            for id in ids {
                self.say(json!({ "do": "set", "id": id, "parts": parts }));
            }
        }
        let blank = self.blank(part);
        let names = (part == "Name" && field == "text" && ids.len() == 1).then(|| {
            let old = self
                .document
                .state
                .find(ids[0])
                .map(|thing| thing.name().to_owned());
            [
                old.unwrap_or_default(),
                value.as_str().unwrap_or_default().to_owned(),
            ]
        });
        self.edit(merge, |state| {
            if let Some([old, new]) = &names {
                crate::refs::renamed(state, ids[0], [old, new]);
            }
            for id in ids {
                state.change(*id, |thing| {
                    let slot = thing
                        .parts
                        .entry(part.to_owned())
                        .or_insert_with(|| blank.clone());
                    if field.is_empty() {
                        *slot = value.clone();
                    } else {
                        slot[field] = value.clone();
                    }
                });
            }
        });
        if let Some([old, new]) = &names {
            self.rename_in_code([old, new]);
        }
    }

    pub fn set_places(&mut self, places: Vec<(u32, Value)>, merge: &str) {
        let (posed, places): (Vec<_>, Vec<_>) = places.into_iter().partition(|(id, _)| self.is_posed(*id));
        for (id, place) in posed {
            self.record(id, &place, merge);
        }
        if places.is_empty() {
            return;
        }
        if self.running && !self.away {
            for (id, place) in &places {
                self.say(json!({ "do": "set", "id": id, "parts": { "Place": place } }));
            }
        }
        self.edit(merge, |state| {
            for (id, place) in places {
                state.change(id, |thing| {
                    thing.parts.insert("Place".into(), place);
                });
            }
        });
    }

    pub fn set_world(&mut self, name: &str, field: &str, value: Value, merge: &str) {
        if self.retouch(0, name, field, &value, merge) {
            return;
        }
        let blank = self.blank(name);
        let turns_flat = name == "Space" && field == "flat" && value == true && !self.is_flat();
        self.edit(merge, |state| {
            if turns_flat {
                state.face_cameras();
            }
            let slot = Arc::make_mut(&mut state.world)
                .entry(name.to_owned())
                .or_insert(blank);
            slot[field] = value;
        });
    }

    pub fn blank(&self, name: &str) -> Value {
        let groups = ["parts", "world"].iter();
        let kinds = groups
            .filter_map(|group| self.catalogue.get(group)?.as_array())
            .flatten();
        let mut found = kinds.filter(|kind| text(kind, "name") == name);
        let value = found.next().and_then(|kind| kind.get("value")).cloned();
        value.unwrap_or_else(|| json!({}))
    }

    pub fn global(&self, id: u32) -> Affine3A {
        self.place_of(id, true)
    }

    pub fn still(&self, id: u32) -> Affine3A {
        self.place_of(id, false)
    }

    pub(super) fn place_of(&self, id: u32, live: bool) -> Affine3A {
        let mut result = Affine3A::IDENTITY;
        let mut next = id;
        for _ in 0..32 {
            let Some(thing) = self.document.state.find(next) else {
                break;
            };
            let moving = self.live_part(next, "Place").filter(|_| live);
            let moving = moving.or_else(|| self.reel.posed.get(&next).filter(|_| live));
            let place = moving.or_else(|| thing.parts.get("Place"));
            if let Some(place) = place {
                let [position, rotation, scale] = local_of(place);
                result = matrix(position, rotation, scale) * result;
            }
            next = thing.parent;
            if next == 0 {
                break;
            }
        }
        result
    }

    pub fn bounds(&self) -> [Vec3; 2] {
        let own = number(&self.live, "id") as u32 == self.selection;
        let corner = |name: &str| vector(&self.live, name, Vec3::ZERO);
        if own {
            [corner("low"), corner("high")]
        } else {
            [Vec3::ZERO; 2]
        }
    }
}

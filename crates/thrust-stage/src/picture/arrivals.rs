use super::Show;
use crate::coarse;
use crate::loader::{Loaded, Surfaces, Wanted};
use crate::physics;
use crate::shards;
use std::sync::Arc;
use thrust_play::Shape;

fn name_of(wanted: &Wanted) -> String {
    match wanted {
        Wanted::Model(path)
        | Wanted::Rig(path)
        | Wanted::Sky(path)
        | Wanted::Scan(path)
        | Wanted::Film(path)
        | Wanted::Field(path)
        | Wanted::Prints(path)
        | Wanted::Rooms(path)
        | Wanted::Glimmer(path)
        | Wanted::Profile(path) => path.clone(),
        Wanted::Surfaces(used) => used.maps().next().cloned().unwrap_or_default(),
    }
}

impl Show {
    pub fn collect(&mut self) -> bool {
        #[cfg(feature = "live")]
        let mut changed = self.switch_light();
        #[cfg(not(feature = "live"))]
        let mut changed = false;
        changed |= self.is_calm();
        let patient = self.rested();
        if !self.loader.is_due(patient) {
            return changed;
        }
        while let Some((wanted, outcome)) = self.loader.take() {
            (changed, self.arrived) = (true, true);
            let name = name_of(&wanted);
            match outcome {
                Ok(loaded) => self.absorb(wanted, name, loaded),
                Err(error) => {
                    self.solids.remove(&(Shape::Model, name.clone()));
                    self.models.remove(&name);
                    self.husks.lose(&name);
                    self.model_editions.clear();
                    self.skies.take(&name, None);
                    self.wide.lose(&name);
                    if matches!(wanted, Wanted::Film(_)) {
                        self.screens.take(&name, None);
                    }
                    let _ = self.scans.take(&mut self.renderer, &name, None);
                    if let Wanted::Surfaces(used) = &wanted {
                        self.known.remove(used);
                    }
                    if self.loader.failed(wanted) {
                        self.problems.push(format!("{name}: {}", error.message));
                    }
                    self.stale = true;
                }
            }
        }
        changed
    }

    fn absorb(&mut self, wanted: Wanted, name: String, loaded: Loaded) {
        match loaded {
            Loaded::Model(model) => {
                let used = model.materials.iter().map(Surfaces::of);
                self.known.extend(used.filter(|used| !used.plain()));
                self.solids.remove(&(Shape::Model, name.clone()));
                let (piece, worn) = (
                    shards::is_piece(&name),
                    self.drawn.keys().any(|key| key.is_of(&name)),
                );
                if coarse::parted(&name).1 == 0 && !piece {
                    let shape = physics::Solid::of(&name, &model, &self.loader.store);
                    let shape = Arc::new(shape);
                    self.shapes.push((name.clone(), shape));
                }
                self.husks.lose(&name);
                self.models.insert(name, model);
                self.model_editions.clear();
                if piece && !worn {
                    return;
                }
            }
            Loaded::Rig(body) => {
                self.moves.push((name.clone(), body.moves()));
                self.bodies.insert(name, body);
                self.cast.forget();
            }
            Loaded::Sky(backdrop) => return self.skies.take(&name, Some(backdrop)),
            Loaded::Scan(splats) => {
                if let Err(error) = self.scans.take(&mut self.renderer, &name, Some(&splats)) {
                    self.problems.push(format!("{name}: {}", error.message));
                }
                return;
            }
            Loaded::Film(reel) => {
                self.lengths.push((name.clone(), reel.seconds() as f32));
                return self.screens.take(&name, Some(reel));
            }
            Loaded::Surfaces => {
                if let Wanted::Surfaces(used) = wanted {
                    self.known.insert(used);
                }
            }
            Loaded::Field(field) => {
                self.wide.fields.insert(name, field);
                self.wide.sown = self.wide.sown.wrapping_add(1);
                return;
            }
            Loaded::Prints(prints) => {
                self.wide.prints.insert(name, prints);
                return;
            }
            Loaded::Rooms(rooms) => {
                self.wide.rooms.insert(name, rooms);
                return;
            }
            Loaded::Glimmer(light) => {
                self.wide.glimmers.insert(name, light);
                return;
            }
            Loaded::Profile(profile) => {
                self.wide.profiles.insert(name, profile);
            }
        }
        self.stale = true;
    }
}

use super::Show;
use super::stock::Stand;
use crate::loader::{Surfaces, Wanted};
use thrust_core::QuickSet;
use thrust_play::{Look, Shape};

impl Show {
    pub fn load_first(&mut self, wanted: bool) {
        self.patient = wanted;
    }

    pub(super) fn is_held(&mut self, stand: &Stand) -> bool {
        if !self.patient {
            return false;
        }
        if std::mem::take(&mut self.arrived) || !self.loader.is_busy() {
            self.ask_ahead(stand);
        }
        self.loader.is_busy()
    }

    fn ask_ahead(&mut self, stand: &Stand) {
        let looks = stand.entities.iter();
        let looks = looks.filter_map(|entity| stand.world.get::<Look>(*entity));
        let mut seen = QuickSet::default();
        for look in looks.filter(|look| !look.hidden) {
            if !look.material.is_empty() {
                if seen.insert((String::new(), look.material.clone())) {
                    self.ask_finish(&look.material);
                }
                if look.shape == Shape::Model {
                    self.ask_model(&look.model);
                }
            } else if look.shape == Shape::Model && seen.insert((look.model.clone(), String::new())) {
                self.ask_whole(&look.model);
            }
        }
        for (_, file) in &self.wide.scatters {
            if !file.is_empty() && !self.wide.fields.contains_key(file) {
                self.loader.ask(Wanted::Field(file.clone()));
            }
        }
        if let Some((snow, _)) = self.wide.snow() {
            self.ask_finish(&snow);
        }
        let prints: Vec<_> = self.wide.prints.values().cloned().collect();
        let mut printed = QuickSet::default();
        for print in prints.iter().flat_map(|prints| prints.iter()) {
            if printed.insert(print.material.as_str()) {
                self.ask_finish(&print.material);
            }
        }
        let fields: Vec<_> = self.wide.fields.values().cloned().collect();
        for field in fields {
            self.ask_whole(&field.model);
            self.names_of(&field);
        }
    }

    fn ask_model(&mut self, model: &str) {
        if !model.is_empty() && !self.models.contains_key(model) {
            self.loader.ask(Wanted::Model(model.to_owned()));
        }
    }

    fn ask_whole(&mut self, model: &str) {
        self.ask_model(model);
        let Some(model) = self.models.get(model).cloned() else {
            return;
        };
        for source in &model.materials {
            self.ask_finish(&source.name);
        }
    }

    fn ask_finish(&mut self, name: &str) {
        let (mut names, mut seen) = (vec![name.to_owned()], QuickSet::default());
        while let Some(name) = names.pop() {
            let Some((_, finish)) = self.finishes.get(&name) else {
                continue;
            };
            let used: Surfaces = finish.surfaces();
            if !used.plain() && !self.known.contains(&used) {
                self.loader.ask(Wanted::Surfaces(used));
            }
            if seen.insert(name) {
                names.push(finish.base.clone());
                names.extend(finish.behind.iter().cloned());
            }
        }
    }
}

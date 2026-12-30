use super::*;
use crate::desk::quotes::Shelf;

impl Work {
    pub(super) fn fill_shelf(&mut self) -> bool {
        if !self.desk.take_wish() {
            return false;
        }
        let stem = |path: &PathBuf| path.file_stem().map(|name| name.to_string_lossy().into_owned());
        let binds = self.binds();
        let mut things = std::collections::BTreeMap::<String, Vec<String>>::new();
        for thing in &self.document.state.things {
            let parts = things.entry(thing.name().to_owned()).or_default();
            parts.extend(thing.parts.keys().cloned());
        }
        self.desk.give_shelf(Shelf {
            actions: binds
                .list
                .iter()
                .map(|bind| (bind.name.clone(), bind.keys.join(", ")))
                .collect(),
            scenes: self.scenes.clone(),
            prefabs: self.prefabs.iter().filter_map(stem).collect(),
            materials: self.document.state.materials.keys().cloned().collect(),
            assets: self.assets.clone(),
            things: things.into_iter().collect(),
        });
        true
    }
}

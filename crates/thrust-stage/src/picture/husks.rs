use super::Show;
use crate::coarse;
use std::sync::Arc;
use std::time::{Duration, Instant};
use thrust_asset::{Mesh, Model, ModelPart};
use thrust_core::{QuickSet, Result, parallel};

const REST: Duration = Duration::from_secs(2);

pub(super) struct Husks {
    bare: QuickSet<String>,
    used: Instant,
    lean: bool,
}

impl Default for Husks {
    fn default() -> Self {
        Self {
            bare: QuickSet::default(),
            used: Instant::now(),
            lean: !cfg!(feature = "live"),
        }
    }
}

impl Husks {
    pub fn lose(&mut self, name: &str) {
        self.bare.remove(name);
        self.used = Instant::now();
    }
}

fn husk(model: &Model) -> Model {
    let parts = model.parts.iter().map(|part| ModelPart {
        node: part.node,
        material: part.material,
        mesh: Mesh::default(),
    });
    Model {
        materials: model.materials.clone(),
        parts: parts.collect(),
    }
}

impl Show {
    fn fill_out(&mut self, names: Vec<String>) -> Result<()> {
        self.husks.used = Instant::now();
        if names.is_empty() {
            return Ok(());
        }
        let store = &self.loader.store;
        let whole = parallel::map(&names, |name| coarse::load(store, name))?;
        for (name, model) in names.into_iter().zip(whole) {
            self.husks.bare.remove(&name);
            self.models.insert(name, Arc::new(model));
        }
        self.solids.clear();
        Ok(())
    }

    pub(super) fn flesh(&mut self, name: &str) -> Result<()> {
        if !self.husks.lean {
            return Ok(());
        }
        let bare = self.husks.bare.contains(name).then(|| name.to_owned());
        self.fill_out(bare.into_iter().collect())
    }

    pub(super) fn flesh_all<'a>(&mut self, names: impl Iterator<Item = &'a str>) -> Result<()> {
        if self.husks.bare.is_empty() {
            return Ok(());
        }
        let names: QuickSet<_> = names.collect();
        let bare = self.husks.bare.iter();
        let bare = bare.filter(|name| names.contains(coarse::parted(name).0));
        self.fill_out(bare.cloned().collect())
    }

    pub(super) fn shed(&mut self) {
        let busy = self.stale || self.loader.is_busy() || self.is_restless();
        if !self.husks.lean || busy || self.husks.used.elapsed() < REST {
            return;
        }
        let mut old = Vec::new();
        for (name, model) in &mut self.models {
            if self.husks.bare.insert(name.clone()) {
                let bare = Arc::new(husk(model));
                old.push(std::mem::replace(model, bare));
            }
        }
        if !old.is_empty() {
            let solids = std::mem::take(&mut self.solids);
            std::thread::spawn(move || drop((old, solids)));
        }
    }
}

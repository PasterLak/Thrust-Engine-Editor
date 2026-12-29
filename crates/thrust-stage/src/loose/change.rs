use super::{Loose, Stamps, learn, loose, plan, read, root, stamped, wear};
use crate::walk::Walk;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use thrust_core::Result;
use thrust_ecs::{Entity, World};
use thrust_play::lua::slots::{self, find_part, is_loose, part_name};
use thrust_play_build::blocks::packs;
use thrust_reflect::Value;
use thrust_reload::Reload;

const LOOK: Duration = Duration::from_millis(250);

pub struct Watch {
    folder: PathBuf,
    walk: Arc<Walk>,
    stamps: Stamps,
    packs: Stamps,
    looked: Instant,
    known: loose::Loose,
    number: u32,
}

struct Kept {
    parts: Vec<(Entity, &'static str, Value)>,
    shared: Option<Value>,
}

impl Watch {
    pub fn new(folder: &Path, stamps: Stamps, known: loose::Loose) -> Self {
        Self {
            folder: folder.to_owned(),
            walk: Walk::of(root(folder)),
            stamps,
            packs: stamped(packs::files(root(folder)).into_iter()),
            looked: Instant::now(),
            known,
            number: 0,
        }
    }
}

impl Loose {
    fn take_out(&self, world: &mut World) -> Result<Kept> {
        let entities: Vec<_> = world.entities().collect();
        let mut parts = Vec::new();
        for kind in self.types.components().iter().filter(|kind| is_loose(kind.path)) {
            for entity in &entities {
                if let Some(value) = (kind.pick)(world, *entity, &[]) {
                    parts.push((*entity, part_name(kind), value));
                    (kind.remove)(world, *entity)?;
                }
            }
        }
        let mut shared = self.types.resources().iter();
        let shared = shared.find(|kind| is_loose(kind.path));
        Ok(Kept {
            parts,
            shared: shared.and_then(|kind| (kind.pick)(world, &[])),
        })
    }

    fn put_back(&self, world: &mut World, kept: Kept) -> Result<()> {
        let known: Vec<_> = self.types.components().iter().map(part_name).collect();
        for (entity, name, value) in kept.parts {
            if known.contains(&name) {
                let kind = find_part(&self.types, name)?;
                (kind.patch)(world, entity, &(kind.adapt)(&value)?)?;
            }
        }
        world.insert_resource(slots::Everyone::default());
        let mut shared = self.types.resources().iter();
        if let (Some(kind), Some(value)) = (shared.find(|kind| is_loose(kind.path)), kept.shared) {
            (kind.patch)(world, &(kind.adapt)(&value)?)?;
        }
        Ok(())
    }

    pub fn poll(&mut self, world: &mut World) -> Result<Option<Reload>> {
        if self.watch.looked.elapsed() < LOOK {
            return Ok(None);
        }
        self.watch.looked = Instant::now();
        let files = |kind: &str, fits: fn(&Path) -> bool| -> Option<Stamps> {
            let files = self.watch.walk.files(kind)?.into_iter();
            let own = files.filter(|file| fits(&file.path));
            Some(own.map(|file| (file.path, Some(file.stamp.0))).collect())
        };
        let (Some(now), Some(packs)) = (files("scripts", loose::runs), files("assets", packs::is_pack))
        else {
            return Ok(None);
        };
        if now == self.watch.stamps && packs == self.watch.packs {
            return Ok(None);
        }
        if learn(&self.watch.folder).is_err() {
            return Ok(None);
        }
        let Ok((known, texts)) = read(&now) else {
            return Ok(None);
        };
        (self.watch.stamps, self.watch.packs) = (now, packs);
        if known == self.watch.known {
            return Ok(None);
        }
        let old: Vec<_> = self.types.components().iter().map(part_name).collect();
        let kept = self.take_out(world)?;
        wear(&known, &self.watch.stamps, &texts, true);
        self.watch.known = known;
        (self.schedule, self.types) = plan(world)?;
        self.put_back(world, kept)?;
        self.watch.number += 1;
        let new: Vec<_> = self.types.components().iter().map(part_name).collect();
        let loose = |name: &&&'static str| {
            self.watch
                .known
                .pages
                .iter()
                .any(|page| page.part.as_deref() == Some(**name))
        };
        Ok(Some(Reload {
            number: self.watch.number,
            migrated: new.iter().filter(loose).copied().collect(),
            removed: old.into_iter().filter(|name| !new.contains(name)).collect(),
        }))
    }
}

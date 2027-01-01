use crate::coarse;
use crate::physics::Solid;
use crate::scene;
use crate::session::Session;
use serde_json::{Map, Value};
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;
use thrust_asset::AssetStore;
use thrust_core::{Error, Result};
use thrust_play::{Collider, Look, Shape, Thing};
use thrust_reload::Project;

pub struct Trial {
    session: Session,
}

impl Trial {
    pub fn part_name(path: &Path) -> String {
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        thrust_play_build::blocks::part_name(&name)
    }

    fn begin(mut session: Session, saves: &Path, scene: &Value) -> Result<Self> {
        session.keep_in(saves.to_owned());
        let problems = session.load(scene)?;
        if !problems.is_empty() {
            return Err(Error::new("stage.trial", problems.join(", ")));
        }
        Ok(Self { session })
    }

    pub fn built(project: &Project, root: &Path, saves: &Path, scene: &Value) -> Result<Self> {
        Self::begin(Session::built(project, root)?, saves, scene)
    }

    pub fn loose(root: &Path, saves: &Path, scene: &Value) -> Result<Self> {
        Self::begin(Session::live(Path::new(""), root)?, saves, scene)
    }

    pub fn build_walls(&mut self, assets: &Path, cache: &Path) -> Result<usize> {
        let store = Arc::new(AssetStore::folder(assets, cache));
        let (world, _) = self.session.parts();
        let mut query = world.query::<(&Collider, &Look), ()>()?;
        let found = query.on(world)?;
        let solid = found
            .iter()
            .filter(|(own, look)| own.shape == Shape::Model && look.shape == Shape::Model);
        let models: BTreeSet<String> = solid.map(|(_, look)| look.model.clone()).collect();
        for name in &models {
            let model = Arc::new(coarse::load(&store, name)?);
            let solid = Solid::of(name, &model, &store);
            self.session.physics.learn(name.clone(), Arc::new(solid));
        }
        Ok(models.len())
    }

    pub fn step(&mut self) -> Result<Value> {
        self.session.step()?;
        let (world, registry) = self.session.parts();
        let mut things = Map::new();
        for (index, entity) in world.entities().enumerate() {
            let id = world.get::<Thing>(entity).map_or(0, |thing| thing.id);
            let parts = scene::parts_of(world, registry, entity);
            things.insert(format!("{index}:{id}"), parts);
        }
        things.insert("world".into(), scene::resources(world, registry));
        Ok(Value::Object(things))
    }
}

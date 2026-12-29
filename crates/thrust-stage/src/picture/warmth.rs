use super::Show;
use std::path::PathBuf;
use std::sync::Arc;
use thrust_ecs::World;
use thrust_gl::BakedLight;
use thrust_play::Level;
use thrust_play::places::Places;

#[derive(Default)]
pub struct Warmth {
    scene: Option<String>,
    light: Option<Arc<BakedLight>>,
}

impl Warmth {
    pub fn light(&self) -> Option<Arc<BakedLight>> {
        self.light.clone()
    }

    #[cfg(feature = "live")]
    pub fn forget(&mut self) {
        self.scene = None;
    }
}

impl Show {
    pub fn light_path(&self, scene: &str) -> PathBuf {
        Places::of(&self.root).light(scene)
    }

    pub(super) fn recall_light(&mut self, world: &World) {
        let name = world.resource::<Level>().map_or("", |level| level.name.as_str());
        if self.warmth.scene.as_deref() == Some(name) {
            return;
        }
        let read = std::fs::read(self.light_path(name)).ok();
        let light = match read.as_deref().map(BakedLight::from_bytes) {
            Some(Ok(light)) => Some(Arc::new(light)),
            Some(Err(error)) => {
                self.problems.push(format!("{name}.light: {}", error.message));
                None
            }
            None => None,
        };
        self.stale |= light.is_some() || self.warmth.light.is_some();
        #[cfg(feature = "live")]
        {
            let state = if light.is_some() { "kept" } else { "none" };
            self.oven.news.push(serde_json::json!({ "state": state }));
        }
        self.warmth = Warmth {
            scene: Some(name.to_owned()),
            light,
        };
    }
}

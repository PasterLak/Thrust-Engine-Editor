use super::painter::Painter;
use crate::people::People;
#[cfg(feature = "live")]
use crate::picking::{Ray, hit};
#[cfg(feature = "live")]
use crate::shapes;
#[cfg(feature = "live")]
use std::sync::LazyLock;
use thrust_character::Mannequin;
use thrust_core::math::{Affine3A, Vec3};
use thrust_ecs::Entity;
use thrust_gl::{Instance, Motion, SceneDesc, Visibility};

const AWAY: Vec3 = Vec3::new(0.0, -5000.0, 0.0);
#[cfg(feature = "live")]
const BOX: [Vec3; 2] = [Vec3::new(-0.35, 0.0, -0.3), Vec3::new(0.35, 1.8, 0.3)];

#[derive(Default)]
pub struct Troupe {
    mannequin: Option<Mannequin>,
    room: usize,
    first: usize,
    shown: Vec<(Entity, Affine3A)>,
    before: usize,
}

impl Troupe {
    pub fn lacks(&mut self, count: usize) -> bool {
        let lacks = count > self.room;
        if lacks {
            self.room = count.next_power_of_two();
        }
        lacks
    }

    pub fn enter(&mut self, desc: &mut SceneDesc) {
        self.before = self.room;
        if self.room == 0 {
            return;
        }
        let mannequin = self.mannequin.get_or_insert_with(Mannequin::new);
        let (material, mesh) = (desc.materials.len(), desc.meshes.len());
        desc.materials.extend(Mannequin::materials());
        desc.meshes.push(mannequin.scene_mesh([material, material + 1]));
        desc.skins.push(mannequin.skin(mesh));
        self.first = desc.instances.len();
        desc.instances.extend((0..self.room).map(|_| Instance {
            mesh,
            transform: Affine3A::from_translation(AWAY),
            visibility: Visibility::Solid,
            motion: Motion::Guided,
        }));
    }

    pub fn play(&mut self, renderer: &mut Painter, people: &People) {
        self.shown.clear();
        for (slot, (entity, place, bones)) in people.list().take(self.room).enumerate() {
            renderer.guide(self.first + slot, Some(place));
            if let Some(actor) = renderer.actor(self.first + slot) {
                actor.bones.copy_from_slice(bones);
            }
            self.shown.push((entity, place));
        }
        for slot in self.shown.len()..self.before {
            renderer.guide(self.first + slot, Some(Affine3A::from_translation(AWAY)));
        }
        self.before = self.shown.len();
    }

    #[cfg(feature = "live")]
    pub fn hits(&self, ray: &Ray) -> impl Iterator<Item = (Entity, f32)> {
        static MESH: LazyLock<thrust_asset::Mesh> = LazyLock::new(|| shapes::build(thrust_play::Shape::Box));
        self.shown.iter().filter_map(move |(entity, place)| {
            let [low, high] = BOX;
            let size = Affine3A::from_scale_rotation_translation(
                high - low,
                thrust_core::math::Quat::IDENTITY,
                (low + high) * 0.5,
            );
            let half = Vec3::splat(0.5);
            let found = hit(ray, &(*place * size), [-half, half], std::slice::from_ref(&*MESH))?;
            Some((*entity, found))
        })
    }

    #[cfg(feature = "live")]
    pub fn outline(&self, entity: Entity) -> Option<(Affine3A, [Vec3; 2])> {
        let shown = self.shown.iter().find(|(own, _)| *own == entity)?;
        Some((shown.1, BOX))
    }
}

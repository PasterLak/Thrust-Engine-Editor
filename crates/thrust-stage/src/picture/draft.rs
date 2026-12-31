use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use thrust_asset::{Backdrop, Vertex};
use thrust_core::math::{Affine3A, Vec3};
use thrust_core::{Error, Result};
use thrust_gl::{
    Actor, Effects, Instance, Lamp, Material, MaterialFlags, OwnAir, ParticleRoom, SceneDesc, SceneMesh,
    SceneRoom, SurfaceShader,
};
use thrust_scene::{InstanceId, LampId, MaterialId, MeshId};

#[derive(Clone, Copy)]
pub struct Dress {
    pub material: MaterialId,
    pub shader: usize,
    pub values: [f32; 8],
}

#[derive(Default)]
struct Pose {
    bones: Vec<Affine3A>,
    morphs: Vec<f32>,
}

#[derive(Default)]
pub struct Draft {
    pub desc: SceneDesc,
    pub looks: Vec<SurfaceShader>,
    pub sky: Option<Arc<Backdrop>>,
    pub turned: [f32; 2],
    pub own_air: Option<OwnAir>,
    pub effects: Effects,
    pub volumes: Vec<thrust_render::VolumeEmitter>,
    dresses: BTreeMap<MaterialId, Dress>,
    places: BTreeMap<InstanceId, Affine3A>,
    poses: HashMap<InstanceId, Pose>,
}

fn copy_of(mesh: &SceneMesh) -> SceneMesh {
    SceneMesh {
        parts: mesh.parts.clone(),
        flexible: mesh.flexible,
    }
}

impl Draft {
    pub fn load_scene(&mut self, desc: &SceneDesc) {
        self.dresses.clear();
        self.places.clear();
        self.poses.clear();
        self.desc = SceneDesc {
            materials: desc.materials.clone(),
            meshes: desc.meshes.iter().map(copy_of).collect(),
            instances: desc.instances.clone(),
            lamps: desc.lamps.clone(),
            skins: desc.skins.clone(),
            decals: desc.decals.clone(),
            rooms: desc.rooms.clone(),
            room_light: desc.room_light.clone(),
            snow: desc.snow,
            profiles: desc.profiles.clone(),
            room: SceneRoom::default(),
            particles: ParticleRoom::default(),
            ..SceneDesc::default()
        };
    }

    pub fn add_surface_shader(&mut self, shader: &SurfaceShader) -> usize {
        let known = self.looks.iter().position(|look| look == shader);
        known.unwrap_or_else(|| {
            self.looks.push(shader.clone());
            self.looks.len() - 1
        })
    }

    pub fn dress(&mut self, material: MaterialId, shader: Option<usize>, values: [f32; 8]) {
        match shader {
            Some(shader) => {
                let dress = Dress {
                    material,
                    shader,
                    values,
                };
                self.dresses.insert(material, dress);
            }
            None => {
                self.dresses.remove(&material);
            }
        }
    }

    pub fn add_material(&mut self, material: &Material) -> MaterialId {
        self.desc.materials.push(material.clone());
        MaterialId(self.desc.materials.len() - 1)
    }

    pub fn add_mesh(&mut self, mesh: &SceneMesh) -> MeshId {
        self.desc.meshes.push(copy_of(mesh));
        MeshId(self.desc.meshes.len() - 1)
    }

    pub fn add_instance(&mut self, instance: &Instance) -> InstanceId {
        self.desc.instances.push(*instance);
        InstanceId(self.desc.instances.len() - 1)
    }

    pub fn remove_instance(&mut self, instance: InstanceId) {
        self.guide(instance, Some(Affine3A::from_scale(Vec3::splat(1e-6))));
    }

    pub fn guide(&mut self, instance: InstanceId, place: Option<Affine3A>) {
        if let (Some(place), Some(known)) = (place, self.desc.instances.get_mut(instance.0)) {
            known.transform = place;
            self.places.insert(instance, place);
        }
    }

    pub fn actor(&mut self, instance: InstanceId) -> Option<Actor<'_>> {
        let mesh = self.desc.instances.get(instance.0)?.mesh;
        let skin = self.desc.skins.iter().find(|skin| skin.mesh == mesh)?;
        let pose = self.poses.entry(instance).or_insert_with(|| Pose {
            bones: vec![Affine3A::IDENTITY; skin.bones],
            morphs: vec![0.0; skin.morphs],
        });
        Some(Actor {
            bones: &mut pose.bones,
            morphs: &mut pose.morphs,
        })
    }

    pub fn pose(&mut self, mesh: MeshId, part: usize) -> Option<&mut [Vertex]> {
        let mesh = self.desc.meshes.get_mut(mesh.0).filter(|mesh| mesh.flexible)?;
        Some(&mut mesh.parts.get_mut(part)?.1.vertices)
    }

    pub fn set_lamp(&mut self, lamp: LampId, look: &Lamp) -> Result<()> {
        let known = self.desc.lamps.get_mut(lamp.0);
        *known.ok_or_else(|| Error::new("stage.still", "unknown lamp"))? = *look;
        Ok(())
    }

    pub fn tidy(&mut self) {
        let mut used: Vec<usize> = self.dresses.values().map(|dress| dress.shader).collect();
        used.sort_unstable();
        used.dedup();
        for dress in self.dresses.values_mut() {
            dress.shader = used.binary_search(&dress.shader).unwrap_or(0);
        }
        self.looks = used.iter().map(|index| self.looks[*index].clone()).collect();
    }

    pub fn flags(&self) -> MaterialFlags {
        MaterialFlags::needs(&self.desc)
    }

    pub fn dresses(&self) -> impl Iterator<Item = &Dress> {
        self.dresses.values()
    }

    pub fn places(&self) -> impl Iterator<Item = (InstanceId, Affine3A)> + '_ {
        self.places.iter().map(|(instance, place)| (*instance, *place))
    }

    pub fn pose_into(&self, instance: InstanceId, actor: Actor<'_>) {
        if let Some(pose) = self.poses.get(&instance) {
            for (own, bone) in actor.bones.iter_mut().zip(&pose.bones) {
                *own = *bone;
            }
            for (own, morph) in actor.morphs.iter_mut().zip(&pose.morphs) {
                *own = *morph;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_shaders_in_use_are_compiled() {
        let look = |name: &'static str| SurfaceShader {
            name: name.into(),
            source: "".into(),
        };
        let mut draft = Draft::default();
        assert_eq!(draft.add_surface_shader(&look("soil")), 0);
        assert_eq!(draft.add_surface_shader(&look("lava")), 1);
        assert_eq!(draft.add_surface_shader(&look("soil")), 0);
        let material = draft.add_material(&Material::default());
        draft.dress(material, Some(1), [0.5; 8]);
        draft.tidy();
        assert_eq!(draft.looks, [look("lava")]);
        assert_eq!(draft.dresses().map(|dress| dress.shader).collect::<Vec<_>>(), [0]);
        assert_ne!(draft.flags(), MaterialFlags::ALL);
    }
}

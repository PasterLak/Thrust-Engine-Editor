use super::key::Key;
use super::painter::Painter;
use crate::actors::Moves;
use std::collections::HashMap;
use std::sync::Arc;
use thrust_animation::Pose;
use thrust_asset::{Channel, Rig};
use thrust_core::math::{Affine3A, Vec3};
use thrust_ecs::Entity;
use thrust_gl::{Instance, Material, Motion, SceneDesc, SceneMesh, Skin, Visibility};
use thrust_play::{Actor, Look};

const AWAY: Vec3 = Vec3::new(0.0, -5000.0, 0.0);

pub struct Body {
    rig: Rig,
    names: HashMap<String, usize>,
    root: Option<usize>,
}

pub struct Playing {
    pub entity: Entity,
    pub matrix: Affine3A,
    pub key: Key,
    #[cfg(feature = "live")]
    pub model: String,
    clips: [(String, f32); 2],
    share: f32,
    in_place: bool,
}

struct Group {
    body: Arc<Body>,
    materials: Vec<Material>,
    dress: Option<(usize, [f32; 8])>,
    worn: usize,
    room: usize,
    first: usize,
    before: usize,
    poses: [Pose; 2],
}

#[derive(Default)]
pub struct Cast {
    groups: HashMap<Key, Group>,
    pub playing: Vec<Playing>,
}

impl Body {
    pub fn new(rig: Rig) -> Self {
        let names = rig.clips.iter().enumerate();
        let names = names.map(|(at, clip)| (clip.name.clone(), at)).collect();
        let tracks = rig.clips.iter().flat_map(|clip| &clip.tracks);
        let moved = tracks.filter(|track| matches!(track.channel, Channel::Position(_)));
        let root = moved.map(|track| track.joint).min();
        Self { rig, names, root }
    }

    pub fn moves(&self) -> Moves {
        let clips = self.rig.clips.iter();
        clips.map(|clip| (clip.name.clone(), clip.duration)).collect()
    }

    fn show(&self, pose: &mut Pose, (clip, at): &(String, f32), in_place: bool) {
        pose.reset(&self.rig.skeleton);
        let Some(clip) = self.names.get(clip).and_then(|clip| self.rig.clips.get(*clip)) else {
            return;
        };
        pose.sample(clip, *at);
        if in_place
            && let Some(root) = self.root
            && let (Some(joint), Some(rest)) = (pose.joints.get_mut(root), self.rig.skeleton.joints.get(root))
        {
            joint.position.x = rest.rest.position.x;
            joint.position.z = rest.rest.position.z;
        }
    }
}

impl Playing {
    pub fn new(entity: Entity, matrix: Affine3A, look: &Look, edition: u32, actor: &Actor) -> Self {
        Self {
            entity,
            matrix,
            key: Key::of(look, edition),
            #[cfg(feature = "live")]
            model: look.model.clone(),
            clips: [
                (actor.shown.clone(), actor.at),
                (actor.before.clone(), actor.before_at),
            ],
            share: actor.share(),
            in_place: actor.in_place,
        }
    }

    pub fn preview(&mut self, clip: &str, time: f32, body: &Body) {
        let known = body.names.get(clip).and_then(|clip| body.rig.clips.get(*clip));
        let length = known.map_or(0.0, |clip| clip.duration);
        let at = if length > 0.0 { time % length } else { 0.0 };
        self.clips[0] = (clip.to_owned(), at);
        self.share = 1.0;
    }
}

impl Cast {
    pub fn has(&self, key: &Key) -> bool {
        self.groups.contains_key(key)
    }

    pub fn dress(&self, renderer: &mut Painter) -> thrust_core::Result<()> {
        for group in self.groups.values().filter(|group| group.room > 0) {
            let Some((shader, values)) = group.dress else {
                continue;
            };
            for material in group.worn..group.worn + group.materials.len() {
                renderer.dress(material, Some(shader), values)?;
            }
        }
        Ok(())
    }

    pub fn join(
        &mut self,
        key: Key,
        body: Arc<Body>,
        materials: Vec<Material>,
        dress: Option<(usize, [f32; 8])>,
    ) {
        let pose = Pose::rest(&body.rig.skeleton);
        let group = Group {
            body,
            materials,
            dress,
            worn: 0,
            room: 0,
            first: 0,
            before: 0,
            poses: [pose.clone(), pose],
        };
        self.groups.insert(key, group);
    }

    pub fn forget(&mut self) {
        self.groups.clear();
    }

    pub fn lacks(&mut self) -> bool {
        let mut counts: HashMap<&Key, usize> = HashMap::new();
        for playing in &self.playing {
            *counts.entry(&playing.key).or_default() += 1;
        }
        let mut lacks = false;
        for (key, count) in counts {
            if let Some(group) = self.groups.get_mut(key).filter(|group| group.room < count) {
                group.room = count.next_power_of_two();
                lacks = true;
            }
        }
        lacks
    }

    pub fn enter(&mut self, desc: &mut SceneDesc) {
        let playing = &self.playing;
        self.groups
            .retain(|key, _| playing.iter().any(|playing| playing.key == *key));
        for group in self.groups.values_mut().filter(|group| group.room > 0) {
            let (material, mesh) = (desc.materials.len(), desc.meshes.len());
            group.worn = material;
            let rig = &group.body.rig;
            desc.materials.extend(group.materials.iter().cloned());
            let parts = rig.parts.iter();
            desc.meshes.push(SceneMesh {
                parts: parts
                    .map(|part| (material + part.material, part.mesh.clone()))
                    .collect(),
                flexible: false,
            });
            desc.skins.push(Skin::new(mesh, &rig.skeleton, &rig.parts));
            group.first = desc.instances.len();
            group.before = group.room;
            desc.instances.extend((0..group.room).map(|_| Instance {
                mesh,
                transform: Affine3A::from_translation(AWAY),
                visibility: Visibility::Solid,
                motion: Motion::Guided,
            }));
        }
    }

    pub fn play(&mut self, renderer: &mut Painter) {
        for (key, group) in &mut self.groups {
            let mut count = 0;
            for playing in self.playing.iter().filter(|playing| playing.key == *key) {
                let slot = group.first + count;
                count += 1;
                let [pose, other] = &mut group.poses;
                group.body.show(pose, &playing.clips[0], playing.in_place);
                if playing.share < 1.0 {
                    group.body.show(other, &playing.clips[1], playing.in_place);
                    pose.blend(other, 1.0 - playing.share);
                }
                renderer.guide(slot, Some(playing.matrix));
                if let Some(actor) = renderer.actor(slot) {
                    pose.matrices(&group.body.rig.skeleton, actor.bones);
                    for (own, value) in actor.morphs.iter_mut().zip(&pose.morphs) {
                        *own = *value;
                    }
                }
            }
            for slot in count..group.before {
                renderer.guide(group.first + slot, Some(Affine3A::from_translation(AWAY)));
            }
            group.before = count;
        }
    }
}

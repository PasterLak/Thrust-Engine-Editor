use super::key::Key;
use super::painter::Painter;
use crate::actors::Moves;
use std::collections::HashMap;
use std::sync::Arc;
use thrust_animation::{Mask, Pose, joint_named};
use thrust_asset::{Channel, Rig};
use thrust_core::math::{Affine3A, Vec3};
use thrust_ecs::Entity;
use thrust_gl::{Instance, Material, Motion, SceneDesc, SceneMesh, Skin, Visibility};
use thrust_play::{Actor, Bone, Bones, Fingers, Look, RealFingers, soft};
use thrust_scene::{InstanceId, MaterialId, MeshId};

const AWAY: Vec3 = Vec3::new(0.0, -5000.0, 0.0);

type Worn = Option<(usize, [f32; 8])>;

pub struct Body {
    rig: Rig,
    names: HashMap<String, usize>,
    root: Option<usize>,
}

struct Blend {
    clip: (String, f32),
    beside: (String, f32),
    share: f32,
}

pub struct Playing {
    pub entity: Entity,
    pub matrix: Affine3A,
    pub key: Key,
    #[cfg(feature = "live")]
    pub model: String,
    now: Blend,
    before: Blend,
    share: f32,
    over: Blend,
    gesture_from: String,
    in_place: bool,
    bones: Vec<Affine3A>,
}

struct Group {
    body: Arc<Body>,
    materials: Vec<(Material, Worn)>,
    worn: usize,
    room: usize,
    first: usize,
    before: usize,
    poses: [Pose; 3],
    masks: HashMap<String, Mask>,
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
        Moves {
            clips: clips.map(|clip| (clip.name.clone(), clip.duration)).collect(),
            #[cfg(feature = "live")]
            joints: {
                let joints = self.rig.skeleton.joints.iter();
                joints.map(|joint| joint.name.clone()).collect()
            },
        }
    }

    fn mask(&self, from: &str) -> Mask {
        let skeleton = &self.rig.skeleton;
        match joint_named(skeleton, from) {
            Some(joint) => Mask::below(skeleton, joint, 1),
            None => Mask::whole(skeleton),
        }
    }

    fn mix(&self, pose: &mut Pose, spare: &mut Pose, blend: &Blend, in_place: bool) {
        self.show(pose, &blend.clip, in_place);
        if blend.share > 0.0 {
            self.show(spare, &blend.beside, in_place);
            pose.blend(spare, blend.share);
        }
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
            now: Blend {
                clip: (actor.shown.clone(), actor.at),
                beside: (actor.beside.clone(), actor.beside_at),
                share: actor.beside_share,
            },
            before: Blend {
                clip: (actor.before.clone(), actor.before_at),
                beside: (actor.before_beside.clone(), actor.before_beside_at),
                share: actor.before_share,
            },
            share: actor.share(),
            over: Blend {
                clip: (actor.gesture_shown.clone(), actor.gesture_at),
                beside: Default::default(),
                share: soft(actor.gesture_share),
            },
            gesture_from: actor.gesture_from.clone(),
            in_place: actor.in_place,
            bones: Vec::new(),
        }
    }

    pub fn bend(&mut self, own: &Bones) {
        self.bones.extend(own.list.iter().map(Bone::matrix));
    }

    pub fn bend_fingers(&mut self, own: &Fingers, body: &Body, real: Option<&RealFingers>) {
        let binds = body.rig.skeleton.binds.iter();
        let rest: Vec<_> = binds.map(|bind| bind.inverse.inverse()).collect();
        self.bones = own.bones(&rest, real);
    }

    pub fn preview(&mut self, actor: &Actor, time: f32, body: &Body) {
        let still = |clip: &str| {
            let known = body.names.get(clip).and_then(|clip| body.rig.clips.get(*clip));
            let length = known.map_or(0.0, |clip| clip.duration);
            let at = if length > 0.0 { time % length } else { 0.0 };
            (clip.to_owned(), at)
        };
        self.now.clip = still(actor.first());
        self.now.share = 0.0;
        self.share = 1.0;
        self.over.clip = still(&actor.gesture);
        self.over.share = f32::from(!actor.gesture.is_empty());
    }
}

impl Cast {
    pub fn has(&self, key: &Key) -> bool {
        self.groups.contains_key(key)
    }

    pub fn dress(&self, renderer: &mut Painter) -> thrust_core::Result<()> {
        for group in self.groups.values().filter(|group| group.room > 0) {
            for (index, (_, dress)) in group.materials.iter().enumerate() {
                if let Some((shader, values)) = dress {
                    renderer.dress(MaterialId(group.worn + index), Some(*shader), *values)?;
                }
            }
        }
        Ok(())
    }

    pub fn join(&mut self, key: Key, body: Arc<Body>, materials: Vec<(Material, Worn)>) {
        let pose = Pose::rest(&body.rig.skeleton);
        let group = Group {
            body,
            materials,
            worn: 0,
            room: 0,
            first: 0,
            before: 0,
            poses: [pose.clone(), pose.clone(), pose],
            masks: HashMap::new(),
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
            let (material, mesh) = (desc.materials.len(), MeshId(desc.meshes.len()));
            group.worn = material;
            let rig = &group.body.rig;
            desc.materials
                .extend(group.materials.iter().map(|(material, _)| material.clone()));
            let parts = rig.parts.iter();
            desc.meshes.push(SceneMesh {
                parts: parts
                    .map(|part| (MaterialId(material + part.material), part.mesh.clone()))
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
                let slot = InstanceId(group.first + count);
                count += 1;
                let [pose, other, spare] = &mut group.poses;
                group.body.mix(pose, spare, &playing.now, playing.in_place);
                if playing.share < 1.0 {
                    group.body.mix(other, spare, &playing.before, playing.in_place);
                    pose.blend(other, 1.0 - playing.share);
                }
                if playing.over.share > 0.0 {
                    if !group.masks.contains_key(&playing.gesture_from) {
                        let mask = group.body.mask(&playing.gesture_from);
                        group.masks.insert(playing.gesture_from.clone(), mask);
                    }
                    group.body.show(other, &playing.over.clip, playing.in_place);
                    if let Some(mask) = group.masks.get(&playing.gesture_from) {
                        pose.blend_masked(other, mask, playing.over.share);
                    }
                }
                renderer.guide(slot, Some(playing.matrix));
                if let Some(actor) = renderer.actor(slot) {
                    pose.matrices(&group.body.rig.skeleton, actor.bones);
                    for (own, given) in actor.bones.iter_mut().zip(&playing.bones) {
                        *own = *given;
                    }
                    for (own, value) in actor.morphs.iter_mut().zip(&pose.morphs) {
                        *own = *value;
                    }
                }
            }
            for slot in count..group.before {
                renderer.guide(
                    InstanceId(group.first + slot),
                    Some(Affine3A::from_translation(AWAY)),
                );
            }
            group.before = count;
        }
    }
}

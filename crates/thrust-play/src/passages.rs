use crate::{Actor, Controls, Elsewhere, described, part, seek};
use thrust_core::Result;
use thrust_ecs::{Entity, Without, World};
use thrust_reflect::Registry;

pub const ANY_MOVE: &str = "@any";

#[derive(Clone, PartialEq, Debug)]
pub struct MoveRule {
    pub from: String,
    pub press: String,
    pub only: String,
    pub ended: bool,
    pub to: String,
    pub repeat: bool,
    pub fade: f32,
}
described!(MoveRule {
    from: String::new(),
    press: String::new(),
    only: String::new(),
    ended: false,
    to: String::new(),
    repeat: false,
    fade: 0.2
});

pub struct MoveRules {
    pub list: Vec<MoveRule>,
}
part!(MoveRules { list: Vec::new() });

impl MoveRule {
    fn leads_on(&self, clip: &str, is_over: bool) -> bool {
        let rests = !self.ended && self.press.trim().is_empty() && self.only.trim().is_empty();
        let fits = match self.from.as_str() {
            ANY_MOVE => self.to != clip || is_over && !self.to.is_empty(),
            "" => clip.is_empty() || is_over,
            from => from == clip,
        };
        fits && !rests && (is_over || !self.ended)
    }
}

pub fn follow_moves(world: &mut World, registry: &Registry) -> Result<()> {
    let mut query = world.query::<(Entity, &Actor, &MoveRules), Without<Elsewhere>>()?;
    let asked = query.on(world)?;
    let asked = asked.iter().filter(|(_, actor, _)| actor.playing);
    let asked: Vec<_> = asked
        .map(|(own, actor, rules)| {
            let (clip, is_over) = (actor.clip.as_str(), actor.ended);
            let goes_on = |rule: &MoveRule| rule.ended && rule.from == clip;
            let waits = is_over && !clip.is_empty() && rules.list.iter().any(goes_on);
            let able = rules.list.iter();
            let able = able.filter(|rule| !(waits && rule.from.is_empty()));
            let able = able.filter(|rule| rule.leads_on(clip, is_over));
            (own, able.cloned().collect::<Vec<_>>())
        })
        .collect();
    for (own, rules) in asked {
        let next = rules.into_iter().find(|rule| {
            let (press, only) = (rule.press.trim(), rule.only.trim());
            let controls = world.resource::<Controls>();
            let pressed = press.is_empty() || controls.is_some_and(|controls| controls.did(press));
            pressed && (only.is_empty() || seek::holds(world, registry, own, only))
        });
        if let (Some(rule), Some(mut actor)) = (next, world.get_mut::<Actor>(own)) {
            actor.fade = rule.fade.max(0.0);
            match rule.to.as_str() {
                "" => actor.stop(),
                clip if rule.repeat => actor.play(clip),
                clip => actor.play_once(clip),
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Values, engine_types};
    use thrust_core::math::Vec3;

    fn rule(from: &str, only: &str, to: &str) -> MoveRule {
        MoveRule {
            from: from.into(),
            only: only.into(),
            to: to.into(),
            ..MoveRule::default()
        }
    }

    #[test]
    fn a_character_goes_from_move_to_move_by_its_rules() {
        let mut registry = Registry::default();
        engine_types(&mut registry);
        let mut world = World::default();
        crate::begin(&mut world).unwrap();
        let chain = MoveRule {
            ended: true,
            fade: 0.1,
            ..rule("Draw", "", "Aim")
        };
        let list = vec![
            rule(ANY_MOVE, "hurt = yes", "Fall"),
            rule("", "armed = yes", "Draw"),
            MoveRule {
                repeat: true,
                ..chain
            },
            rule("Aim", "armed = no", ""),
            rule("Aim", "", "Never"),
        ];
        let actor = Actor {
            standing: "Idle".into(),
            ..Actor::default()
        };
        let own = world.spawn((actor, MoveRules { list })).unwrap();
        let mut go = |values: &[(&str, &str)], steps: u32| {
            for (name, value) in values {
                world.resource_mut::<Values>().unwrap().set(name, value);
            }
            for _ in 0..steps {
                follow_moves(&mut world, &registry).unwrap();
                let mut actor = world.get_mut::<Actor>(own).unwrap();
                actor.advance(1.0 / 60.0, Vec3::ZERO, false, |_| Some(0.5));
            }
            world.get::<Actor>(own).unwrap().shown.clone()
        };
        assert_eq!(go(&[("armed", "no"), ("hurt", "no")], 5), "Idle");
        assert_eq!(go(&[("armed", "yes")], 5), "Draw");
        assert_eq!(go(&[], 40), "Aim");
        assert_eq!(go(&[], 90), "Aim");
        assert_eq!(go(&[("armed", "no")], 5), "Idle");
        assert_eq!(go(&[("hurt", "yes")], 5), "Fall");
    }
}

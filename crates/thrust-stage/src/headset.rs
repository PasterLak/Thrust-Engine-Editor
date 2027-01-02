#[cfg(feature = "rays")]
mod light;
mod mirror;
mod palms;
mod pointing;
mod source;

pub use mirror::Mirror;
#[cfg(feature = "live")]
pub use source::simulated;
pub use source::{Place as Spot, find};

use crate::between::Between;
use crate::eye::{Eye, matrix_of, places};
use crate::picture::eyes::Layers;
use crate::screen::{Screen, is_flat};
use crate::session::{STEP, Session};
use source::{Seen, Source};
use thrust_core::math::{Affine3A, Quat, Vec2, Vec3};
use thrust_core::{Error, Pose, Result};
use thrust_ecs::{Entity, World};
use thrust_gl::Eyes;
use thrust_play::blocks::Moment;
use thrust_play::{Button, Camera, Follows, FrameRate, Place, Thing, Tracked};
use thrust_xr::{Hand, Head};

const MOST_STEPS: f32 = 5.0;
const PUSHED: f32 = 0.5;
const RECALL: f32 = 0.7;
const IDLE: f32 = 0.2;
const TURNING: f32 = 700.0;
const SHAKE_SECONDS: f32 = 0.05;
const TOLD: f32 = 0.5;
const STANDING: f32 = 1.6;

fn joined(base: Pose, inner: Pose) -> Pose {
    Pose {
        position: base.position + base.rotation * inner.position,
        rotation: (base.rotation * inner.rotation).normalize(),
    }
}

fn level(position: Vec3, forward: Vec3) -> Pose {
    Pose {
        position,
        rotation: Quat::from_rotation_y((-forward.x).atan2(-forward.z)),
    }
}

fn middle(head: &Head) -> Pose {
    let [left, right] = head.eyes.map(|eye| eye.pose);
    Pose {
        position: (left.position + right.position) * 0.5,
        rotation: left.rotation,
    }
}

fn origin(eye: &Eye, home: Pose) -> Pose {
    let mut base = level(eye.from, eye.forward);
    if let Some(turn) = eye.turn() {
        base.rotation = turn;
    }
    let back = home.rotation.inverse();
    joined(
        base,
        Pose {
            position: back * -home.position,
            rotation: back,
        },
    )
}

fn stick(hand: &Hand) -> Vec2 {
    let stick = Vec2::from(hand.stick);
    if stick.length() < IDLE { Vec2::ZERO } else { stick }
}

fn held([left, right]: &[Hand; 2], clicks: bool) -> u32 {
    let walk = stick(left);
    let buttons = [
        (Button::Forward, walk.y > PUSHED),
        (Button::Back, walk.y < -PUSHED),
        (Button::Left, walk.x < -PUSHED),
        (Button::Right, walk.x > PUSHED),
        (Button::Run, left.stick_pressed),
        (Button::Down, left.primary),
        (Button::Aim, left.trigger > PUSHED),
        (Button::Fire, right.trigger > PUSHED),
        (Button::Click, clicks),
        (Button::Jump, right.primary),
        (Button::Accept, right.primary),
        (Button::Use, right.secondary),
    ];
    let down = buttons.iter().filter(|(_, down)| *down);
    down.fold(0, |held, (button, _)| held | 1 << *button as u32)
}

fn followers(world: &mut World) -> Result<Vec<(Entity, Follows)>> {
    let mut query = world.query::<(Entity, &Tracked), ()>()?;
    let found = query.on(world)?;
    Ok(found
        .iter()
        .map(|(entity, tracked)| (entity, tracked.follows))
        .collect())
}

fn follow(world: &mut World, base: Pose, head: &Head) -> Result<()> {
    let found = followers(world)?;
    if found.is_empty() {
        return Ok(());
    }
    palms::tell(world, head)?;
    let known = places(world)?;
    for (entity, follows) in found {
        if world.get::<Camera>(entity).is_some() {
            continue;
        }
        let (pose, hand) = match follows {
            Follows::Head => (Some(middle(head)), Hand::default()),
            Follows::LeftHand => (head.hands[0].grip, head.hands[0]),
            Follows::RightHand => (head.hands[1].grip, head.hands[1]),
            Follows::LeftAim => (head.hands[0].aim, head.hands[0]),
            Follows::RightAim => (head.hands[1].aim, head.hands[1]),
            Follows::LeftPalm => (palms::palm(head, 0), head.hands[0]),
            Follows::RightPalm => (palms::palm(head, 1), head.hands[1]),
            Follows::LeftFinger => (palms::finger(head, 0), head.hands[0]),
            Follows::RightFinger => (palms::finger(head, 1), head.hands[1]),
        };
        if let Some(mut tracked) = world.get_mut::<Tracked>(entity) {
            tracked.seen = pose.is_some();
            tracked.trigger = hand.trigger;
            tracked.squeeze = hand.squeeze;
            tracked.stick = stick(&hand);
            tracked.primary = hand.primary;
            tracked.secondary = hand.secondary;
            tracked.menu = hand.menu;
            tracked.bare = hand.bare;
        }
        let Some(pose) = pose.map(|pose| joined(base, pose)) else {
            continue;
        };
        let above = world.get::<Thing>(entity).map_or(0, |thing| thing.parent);
        let above = known.get(&above).filter(|_| above != 0);
        let above = above.map_or(Affine3A::IDENTITY, |parent| matrix_of(world, &known, *parent));
        let own = above.inverse() * Affine3A::from_rotation_translation(pose.rotation, pose.position);
        let (_, turn, position) = own.to_scale_rotation_translation();
        if let Some(mut place) = world.get_mut::<Place>(entity)
            && position.is_finite()
            && turn.is_finite()
        {
            place.position = position;
            place.set_turn(turn.normalize());
        }
    }
    Ok(())
}

fn shakes(world: &mut World) -> Result<[f32; 2]> {
    let mut wanted = [0.0f32; 2];
    if let Some(mut moment) = world.resource_mut::<Moment>() {
        moment.shake_left = 0.0;
        wanted = [moment.humming(); 2];
    }
    for (entity, follows) in followers(world)? {
        let Some(mut tracked) = world.get_mut::<Tracked>(entity) else {
            continue;
        };
        if tracked.shake <= 0.0 {
            continue;
        }
        let shake = std::mem::take(&mut tracked.shake).min(1.0);
        match follows {
            Follows::LeftHand | Follows::LeftAim | Follows::LeftPalm | Follows::LeftFinger => {
                wanted[0] = wanted[0].max(shake);
            }
            Follows::RightHand | Follows::RightAim | Follows::RightPalm | Follows::RightFinger => {
                wanted[1] = wanted[1].max(shake);
            }
            Follows::Head => {}
        }
    }
    Ok(wanted)
}

struct Game {
    session: Session,
    show: Screen,
    home: Option<Pose>,
    pointing: pointing::Pointing,
    owed: f32,
    between: Between,
    recall: f32,
    leaving: bool,
    paced: [f32; 3],
}

impl Game {
    fn eye(&mut self) -> Result<Eye> {
        let seen = self.show.camera(&mut self.session.world)?;
        Ok(seen.unwrap_or(Eye {
            from: Vec3::Y * STANDING,
            forward: Vec3::NEG_Z,
            angle: 1.0,
            lean: None,
        }))
    }

    fn base(&mut self, head: &Head) -> Result<Pose> {
        let own = middle(head);
        if self.recall > RECALL {
            (self.home, self.recall) = (None, f32::NEG_INFINITY);
        }
        let home = *self
            .home
            .get_or_insert_with(|| level(own.position, own.rotation * Vec3::NEG_Z));
        Ok(origin(&self.eye()?, home))
    }

    fn steps(&mut self, head: &Head) -> Result<()> {
        let eye = self.eye()?;
        let frame = self.show.look(&self.session.world, &eye, true);
        let look = [stick(&head.hands[1]).x * TURNING * head.delta, 0.0];
        let (pointer, clicks) = self.point(head)?;
        let fed = (held(&head.hands, clicks), look, [0.0; 2]);
        self.session.hover(&self.show, &frame, fed, ("", pointer))?;
        let waits = self.session.waits(&mut self.show)?;
        self.session.online.idle();
        let passed = if waits { 0.0 } else { head.delta };
        self.owed = (self.owed + passed).min(STEP * MOST_STEPS);
        while self.owed >= STEP {
            self.owed -= STEP;
            if self.owed < STEP {
                self.between.remember(&mut self.session.world)?;
            }
            self.leaving |= self.session.advance()?;
            if self.owed >= STEP {
                let base = self.base(head)?;
                follow(&mut self.session.world, base, head)?;
            }
        }
        Ok(())
    }

    fn tell_pace(&mut self, delta: f32) {
        let [frames, passed, worst] = &mut self.paced;
        (*frames, *passed, *worst) = (*frames + 1.0, *passed + delta, worst.max(delta));
        if *passed < TOLD {
            return;
        }
        let (card, [width, height]) = self.show.effort();
        let rate = FrameRate {
            shown: *frames / *passed,
            worst: *worst * 1000.0,
            card,
            width,
            height,
        };
        if std::env::args().any(|word| word == "--pace") {
            println!(
                "{:.1} a second, worst {:.1} ms, {}",
                rate.shown,
                rate.worst,
                self.show.about()
            );
        }
        self.session.world.insert_resource(rate);
        self.paced = [0.0; 3];
    }

    fn learn(&mut self) {
        for (model, shape) in self.show.shapes.drain(..) {
            self.session.physics.learn(model, shape);
        }
        for (file, seconds) in self.show.lengths.drain(..) {
            self.session.films.learn(file, seconds);
        }
        for (model, moves) in self.show.moves.drain(..) {
            self.session.actors.learn(model, moves);
        }
        let sounds = &mut self.session.sounds;
        for problem in self.show.problems.drain(..).chain(sounds.problems.drain(..)) {
            crate::crashes::tell(&problem);
        }
        for (name, flaws) in self.show.flaws.drain(..) {
            for flaw in flaws {
                eprintln!("shaders/{name}.glsl:{}: {}", flaw.line, flaw.text);
            }
        }
    }

    fn draw(&mut self, head: &Head, layers: &Layers) -> Result<()> {
        let share = (self.owed / STEP).clamp(0.0, 1.0);
        self.between.blend(&mut self.session.world, share);
        let drawn = self.draw_between(head, layers);
        self.between.restore(&mut self.session.world);
        drawn?;
        let base = self.base(head)?;
        follow(&mut self.session.world, base, head)
    }

    fn draw_between(&mut self, head: &Head, layers: &Layers) -> Result<()> {
        let base = self.base(head)?;
        follow(&mut self.session.world, base, head)?;
        let own = joined(base, middle(head));
        let ear = Eye {
            from: own.position,
            forward: own.rotation * Vec3::NEG_Z,
            angle: 1.0,
            lean: None,
        };
        self.session
            .sounds
            .hear(&mut self.session.world, &ear.ear(), &self.session.physics)?;
        let eyes = head.eyes.map(|eye| thrust_core::Eye {
            pose: joined(base, eye.pose),
            ..eye
        });
        let view = Eyes {
            eyes: &eyes,
            time: self.session.at() as f32 * STEP,
            delta: head.delta,
            reset: false,
        };
        let world = &mut self.session.world;
        self.show.draw_eyes(world, &view, layers)
    }
}

pub fn wear(session: Session, (source, show): (Source, Screen), mut mirror: Option<Mirror>) -> Result<()> {
    if is_flat(&session.world) {
        drop(source);
        return Err(Error::new("xr.flat", "a flat scene cannot be shown in a headset"));
    }
    let mut game = Game {
        session,
        show,
        home: None,
        pointing: pointing::Pointing::default(),
        owed: 0.0,
        between: Between::default(),
        recall: 0.0,
        leaving: false,
        paced: [0.0; 3],
    };
    let mut source = source;
    loop {
        let (head, layers, shown) = match source.next(&mut game.show)? {
            Seen::Frame(head, layers, shown) => (head, layers, shown),
            Seen::Nothing => continue,
            Seen::Ended => break,
        };
        #[cfg(feature = "live")]
        if let Err(error) = game.session.poll() {
            eprintln!("{error}");
        }
        let menu = head.hands.iter().any(|hand| hand.menu);
        game.recall = if menu { game.recall + head.delta } else { 0.0 };
        let base = game.base(&head)?;
        follow(&mut game.session.world, base, &head)?;
        game.steps(&head)?;
        game.learn();
        game.tell_pace(head.delta);
        game.draw(&head, &layers)?;
        let felt = game.felt()?;
        source.shake(felt)?;
        if let Some(shown) = shown {
            source.finish(shown)?;
        }
        if mirror.as_mut().is_some_and(Mirror::is_closed) {
            (mirror, game.leaving) = (None, true);
        }
        if std::mem::take(&mut game.leaving) && source.leave()? {
            break;
        }
    }
    #[cfg(feature = "live")]
    source.report(&mut game.show)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use thrust_xr::SimulatedHead;

    fn close(one: Vec3, other: Vec3) {
        assert!((one - other).length() < 1e-4, "{one} {other}");
    }

    #[test]
    fn the_head_starts_where_the_camera_is_and_then_moves_freely() {
        let eye = Eye {
            from: Vec3::new(4.0, 1.7, -2.0),
            forward: Vec3::new(1.0, -0.5, 0.0).normalize(),
            angle: 1.0,
            lean: None,
        };
        let start = level(Vec3::new(0.3, 1.5, 0.2), Vec3::NEG_Z);
        let base = origin(&eye, start);
        let same = joined(base, start);
        close(same.position, eye.from);
        close(same.rotation * Vec3::NEG_Z, Vec3::X);
        let ahead = Pose {
            position: start.position + Vec3::new(0.0, 0.1, -0.5),
            ..start
        };
        close(joined(base, ahead).position, eye.from + Vec3::new(0.5, 0.1, 0.0));
    }

    #[test]
    fn controllers_press_the_buttons_of_the_game() {
        let left = Hand {
            stick: [0.1, 0.9],
            ..Hand::default()
        };
        let right = Hand {
            trigger: 1.0,
            primary: true,
            ..Hand::default()
        };
        let bits = held(&[left, right], true);
        let down = |button: Button| bits & 1 << button as u32 != 0;
        assert!(down(Button::Forward) && down(Button::Fire) && down(Button::Jump));
        assert!(!down(Button::Left) && !down(Button::Use) && !down(Button::Back));
    }

    #[test]
    fn hands_move_their_things_also_inside_of_others() {
        let mut world = World::new(thrust_ecs::WorldLimits::default());
        let parent = Thing { id: 1, parent: 0 };
        world
            .spawn((parent, Place::at(Vec3::new(10.0, 0.0, 0.0))))
            .unwrap();
        let own = Thing { id: 2, parent: 1 };
        let hand = world.spawn((own, Place::default(), Tracked::default())).unwrap();
        let mut head = SimulatedHead::new(90.0).wait();
        head.hands[1].squeeze = 0.7;
        let grip = head.hands[1].grip.unwrap().position;
        follow(&mut world, level(Vec3::ZERO, Vec3::NEG_Z), &head).unwrap();
        close(
            world.get::<Place>(hand).unwrap().position,
            grip - Vec3::new(10.0, 0.0, 0.0),
        );
        let tracked = world.get::<Tracked>(hand).unwrap();
        assert!(tracked.seen && tracked.squeeze == 0.7);
    }
}

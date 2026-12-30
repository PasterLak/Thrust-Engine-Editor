mod palms;
mod pointing;

use crate::eye::{Eye, matrix_of, places};
use crate::screen::{Screen, is_flat};
use crate::session::{STEP, Session};
use std::path::Path;
#[cfg(feature = "live")]
use std::path::PathBuf;
#[cfg(feature = "live")]
use thrust_core::Fov;
use thrust_core::math::{Affine3A, Quat, Vec2, Vec3};
use thrust_core::{Error, HostLayer, Pose, Result};
use thrust_ecs::{Entity, World};
use thrust_gl::Eyes;
use thrust_platform::GlContext;
use thrust_play::blocks::Moment;
use thrust_play::{Button, Camera, Follows, Place, Thing, Tracked};
#[cfg(feature = "live")]
use thrust_xr::SimulatedHead;
use thrust_xr::{Hand, Head, Headset, Phase, Side};

const MOST_STEPS: f32 = 5.0;
const PUSHED: f32 = 0.5;
const RECALL: f32 = 0.7;
const IDLE: f32 = 0.2;
const TURNING: f32 = 700.0;
const SHAKE_SECONDS: f32 = 0.05;
const STANDING: f32 = 1.6;
#[cfg(feature = "live")]
const WARMING: u32 = 40;

#[cfg(feature = "live")]
pub struct Model {
    name: &'static str,
    size: [u32; 2],
    rate: f32,
    sides: [f32; 4],
}

#[cfg(feature = "live")]
const MODELS: [Model; 6] = [
    model("Quest 3", [2064, 2208], 90.0, [54.0, 40.0, 44.0, 48.0]),
    model("Quest 2", [1832, 1920], 90.0, [49.0, 45.0, 47.0, 48.0]),
    model("Index", [1440, 1600], 120.0, [54.0, 50.0, 54.0, 54.0]),
    model("Vive", [1080, 1200], 90.0, [54.0, 51.0, 55.0, 55.0]),
    model("Reverb G2", [2160, 2160], 90.0, [49.0, 42.0, 45.0, 45.0]),
    model("Pico 4", [2160, 2160], 90.0, [52.0, 47.0, 52.0, 52.0]),
];

#[cfg(feature = "live")]
const fn model(name: &'static str, size: [u32; 2], rate: f32, sides: [f32; 4]) -> Model {
    Model {
        name,
        size,
        rate,
        sides,
    }
}

pub enum Source {
    Worn(Box<thrust_xr::Session<GlContext>>),
    #[cfg(feature = "live")]
    Simulated {
        head: SimulatedHead,
        layers: Option<[HostLayer; 2]>,
        model: &'static Model,
        left: u32,
        seen: u32,
        spent: Vec<f32>,
        picture: PathBuf,
    },
}

enum Seen {
    Frame(
        Box<Head>,
        [HostLayer; 2],
        Option<Box<thrust_xr::Frame<HostLayer>>>,
    ),
    Nothing,
    Ended,
}

pub fn find(title: &str) -> Result<(Source, GlContext, [u32; 2])> {
    let headset = Headset::find(title)?;
    let size = headset.eye_size();
    let (session, context) = headset.start_classic(false)?;
    Ok((Source::Worn(Box::new(session)), context, size))
}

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
    let base = level(eye.from, eye.forward);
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

impl Source {
    #[cfg_attr(not(feature = "live"), allow(unused_variables))]
    fn next(&mut self, show: &mut Screen) -> Result<Seen> {
        match self {
            Self::Worn(session) => {
                if session.poll()? == Phase::Ended {
                    return Ok(Seen::Ended);
                }
                Ok(match session.wait()? {
                    Some(frame) => Seen::Frame(Box::new(frame.head), frame.targets, Some(Box::new(frame))),
                    None => Seen::Nothing,
                })
            }
            #[cfg(feature = "live")]
            Self::Simulated {
                head,
                layers,
                left,
                model,
                spent,
                seen,
                ..
            } => {
                *seen += 1;
                if *seen > WARMING {
                    spent.push(show.stats().0 as f32);
                }
                if *left == 0 {
                    return Ok(Seen::Ended);
                }
                *left -= 1;
                let known = match *layers {
                    Some(known) => known,
                    None => *layers.insert(show.stand_in_layers()?),
                };
                let mut look = head.wait();
                let [outer, inner, up, down] = model.sides.map(f32::to_radians);
                let left = Fov::from_angles([-outer, inner, up, -down]);
                (look.eyes[0].fov, look.eyes[1].fov) = (left, left.mirrored());
                Ok(Seen::Frame(Box::new(look), known, None))
            }
        }
    }

    fn shake(&self, wanted: [f32; 2]) -> Result<()> {
        match self {
            Self::Worn(session) => {
                for (side, strength) in [Side::Left, Side::Right].into_iter().zip(wanted) {
                    if strength > 0.0 {
                        session.pulse(side, strength, SHAKE_SECONDS)?;
                    }
                }
                Ok(())
            }
            #[cfg(feature = "live")]
            Self::Simulated { .. } => Ok(()),
        }
    }

    fn leave(&self) -> Result<bool> {
        match self {
            Self::Worn(session) => session.leave().map(|()| false),
            #[cfg(feature = "live")]
            Self::Simulated { .. } => Ok(true),
        }
    }
}

struct Game {
    session: Session,
    show: Screen,
    home: Option<Pose>,
    pointing: pointing::Pointing,
    owed: f32,
    recall: f32,
    leaving: bool,
}

impl Game {
    fn eye(&mut self) -> Result<Eye> {
        let seen = self.show.camera(&mut self.session.world)?;
        Ok(seen.unwrap_or(Eye {
            from: Vec3::Y * STANDING,
            forward: Vec3::NEG_Z,
            angle: 1.0,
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
        let passed = if waits { 0.0 } else { head.delta };
        self.owed = (self.owed + passed).min(STEP * MOST_STEPS);
        while self.owed >= STEP {
            self.owed -= STEP;
            self.session.step()?;
            self.leaving |= self.session.wants_out();
            match self.session.travel() {
                Ok(went) => went
                    .iter()
                    .flat_map(|(_, problems)| problems)
                    .for_each(|problem| eprintln!("{problem}")),
                Err(error) => eprintln!("{error}"),
            }
        }
        Ok(())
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
            eprintln!("{problem}");
        }
        for (name, flaws) in self.show.flaws.drain(..) {
            for flaw in flaws {
                eprintln!("shaders/{name}.glsl:{}: {}", flaw.line, flaw.text);
            }
        }
    }

    fn draw(&mut self, head: &Head, layers: &[HostLayer; 2]) -> Result<()> {
        let base = self.base(head)?;
        follow(&mut self.session.world, base, head)?;
        let own = joined(base, middle(head));
        let ear = Eye {
            from: own.position,
            forward: own.rotation * Vec3::NEG_Z,
            angle: 1.0,
        };
        self.session.sounds.hear(&mut self.session.world, &ear.ear())?;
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

pub fn wear(
    session: Session,
    (mut source, context, size): (Source, GlContext, [u32; 2]),
    [folder, cache]: [&Path; 2],
) -> Result<()> {
    if is_flat(&session.world) {
        return Err(Error::new("xr.flat", "a flat scene cannot be shown in a headset"));
    }
    let mut game = Game {
        session,
        show: Screen::new(context, None, size, folder, cache)?,
        home: None,
        pointing: pointing::Pointing::default(),
        owed: 0.0,
        recall: 0.0,
        leaving: false,
    };
    loop {
        let (head, layers, frame) = match source.next(&mut game.show)? {
            Seen::Frame(head, layers, frame) => (head, layers, frame),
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
        game.draw(&head, &layers)?;
        let felt = game.felt()?;
        source.shake(felt)?;
        if let (Source::Worn(session), Some(frame)) = (&mut source, frame) {
            session.finish(*frame)?;
        }
        if std::mem::take(&mut game.leaving) && source.leave()? {
            break;
        }
    }
    #[cfg(feature = "live")]
    if let Source::Simulated {
        layers: Some(layers),
        picture,
        model,
        spent,
        ..
    } = &mut source
    {
        game.show.save_eyes(layers, picture)?;
        spent.sort_by(f32::total_cmp);
        let middle = spent.get(spent.len() / 2).copied().unwrap_or_default();
        println!(
            "{}",
            serde_json::json!({ "gpu": middle, "limit": 1000.0 / model.rate })
        );
    }
    Ok(())
}

#[cfg(feature = "live")]
pub fn simulated(order: &str) -> Result<(Source, GlContext, [u32; 2])> {
    let bad = || Error::new("xr.simulated", "frames, a headset and a picture are needed");
    let mut words = order.splitn(3, ':');
    let mut word = || words.next().ok_or_else(bad);
    let (frames, name, picture) = (word()?, word()?, word()?);
    let model = MODELS.iter().find(|model| model.name == name).ok_or_else(bad)?;
    let source = Source::Simulated {
        head: SimulatedHead::new(model.rate),
        layers: None,
        model,
        left: frames.parse().map_err(|_| bad())?,
        seen: 0,
        spent: Vec::new(),
        picture: picture.into(),
    };
    Ok((source, crate::server::offscreen()?, model.size))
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

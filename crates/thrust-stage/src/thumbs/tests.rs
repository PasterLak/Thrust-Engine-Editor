use super::*;
use crate::loose::tests::TURN;
use serde_json::{Value, json};
use std::path::Path;
use std::sync::{MutexGuard, PoisonError};

const SIZE: [u32; 2] = [1600, 900];
const STICK: [f32; 2] = [0.15, 0.75];
const JUMP: [f32; 2] = [0.9, 0.8];
const EMPTY: [f32; 2] = [0.6, 0.4];
const BUTTON: [f32; 2] = [0.5, 0.2];

struct Phone {
    session: Session,
    flat: Flat,
    seen: Input,
    _turn: MutexGuard<'static, ()>,
}

fn thing(id: u32, at: [f32; 2], size: f32, layer: i32, part: &str, value: Value) -> Value {
    let [x, y] = [(at[0] * 2.0 - 1.0) * 80.0 / 9.0, (1.0 - at[1] * 2.0) * 5.0];
    json!({ "id": id, "parent": 0, "parts": {
        "Name": { "text": format!("Thing {id}") },
        "Place": { "position": [x, y, 0.0], "scale": [size, size, 1.0] },
        "Sprite": { "layer": layer, "on_screen": true },
        part: value,
    }})
}

impl Phone {
    fn new(always: bool) -> Self {
        let turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
        let root = std::env::temp_dir().join(format!("thrust-thumbs-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let mut session = Session::live(Path::new(""), &root).unwrap();
        let things = json!([
            thing(
                1,
                STICK,
                2.0,
                10,
                "Thumb",
                json!({ "does": "Stick", "key": "Run", "always": always })
            ),
            thing(
                2,
                JUMP,
                1.0,
                10,
                "Thumb",
                json!({ "key": "Jump", "always": always })
            ),
            thing(
                3,
                [0.5, 0.5],
                40.0,
                1,
                "Thumb",
                json!({ "does": "Look", "always": always })
            ),
            thing(4, BUTTON, 1.0, 20, "Press", json!({})),
        ]);
        let problems = session.load(&json!({ "version": 1, "things": things })).unwrap();
        assert!(problems.is_empty(), "{problems:?}");
        session.step().unwrap();
        let flat = Flat::new(None, &root).unwrap();
        Self {
            session,
            flat,
            seen: Input::default(),
            _turn: turn,
        }
    }

    fn frame(&mut self, fingers: &[(u64, [f32; 2], bool)], down: &[&'static str], cursor: [f32; 2]) {
        let fingers = fingers.iter().map(|(id, at, ended)| Finger {
            id: *id,
            at: *at,
            ended: *ended,
        });
        let fingers: Vec<_> = fingers.collect();
        let places = crate::eye::places(&mut self.session.world).unwrap();
        let frame = Frame::screen(SIZE);
        self.flat
            .sync(&mut self.session.world, &places, &frame, SIZE)
            .unwrap();
        self.seen = Input {
            down: down.to_vec(),
            cursor,
            ..Input::default()
        };
        let place = (SIZE, 1.0 / 60.0);
        self.session
            .finger((&self.flat, &frame), &fingers, place, &mut self.seen)
            .unwrap();
    }

    fn touch(&mut self, fingers: &[(u64, [f32; 2], bool)]) {
        self.frame(fingers, &[], [0.5; 2]);
    }
}

#[test]
fn several_fingers_walk_jump_and_look_at_once() {
    let mut phone = Phone::new(false);
    phone.touch(&[(9, EMPTY, false)]);
    phone.touch(&[(9, EMPTY, true)]);
    phone.touch(&[(1, STICK, false)]);
    assert_eq!(phone.seen.stick, [0.0; 4]);
    let right = [STICK[0] + 0.05, STICK[1]];
    phone.touch(&[(1, right, false), (2, JUMP, false), (3, EMPTY, false)]);
    assert!(phone.seen.stick[0] > 0.7 && phone.seen.stick[1].abs() < 0.01);
    assert_eq!(phone.seen.down, ["Space"]);
    let aside = [EMPTY[0] + 0.1, EMPTY[1]];
    phone.touch(&[(1, right, false), (2, JUMP, true), (3, aside, false)]);
    assert!((phone.seen.look[0] - 234.67).abs() < 0.5, "{:?}", phone.seen.look);
    assert_eq!(phone.seen.down, ["Space"]);
    phone.touch(&[(1, [STICK[0] + 0.09, STICK[1]], false)]);
    assert_eq!((phone.seen.stick[0], phone.seen.down.len()), (1.0, 1));
    assert_eq!(phone.seen.look, [0.0; 2]);
}

#[test]
fn a_finger_beside_the_controls_presses_a_button_like_the_mouse() {
    let mut phone = Phone::new(false);
    phone.touch(&[(1, BUTTON, false)]);
    assert_eq!(
        (phone.seen.down.clone(), phone.seen.cursor),
        (vec![MOUSE], BUTTON)
    );
    phone.touch(&[]);
    assert_eq!((phone.seen.down.len(), phone.seen.cursor), (0, BUTTON));
    for _ in 0..10 {
        phone.touch(&[]);
    }
    assert_eq!(phone.seen.cursor, NOWHERE);
}

#[test]
fn a_mouse_or_a_key_puts_the_controls_away() {
    let mut phone = Phone::new(false);
    let shown = |phone: &Phone| phone.session.world.resource::<Controls>().unwrap().fingers;
    phone.touch(&[(1, EMPTY, false)]);
    assert!(shown(&phone));
    phone.frame(&[], &["W"], [0.5; 2]);
    assert!(!shown(&phone));
    phone.frame(&[], &[MOUSE], JUMP);
    assert_eq!((phone.seen.down.clone(), phone.seen.cursor), (vec![MOUSE], JUMP));
    phone.session.on_phone(&json!({ "screen": "portrait" }));
    phone
        .session
        .load(&json!({ "version": 1, "things": [] }))
        .unwrap();
    let kept = phone.session.world.resource::<thrust_play::Phone>().unwrap();
    assert!(kept.here && kept.turned == thrust_play::Turned::Portrait);
    phone.frame(&[], &["W"], [0.5; 2]);
    assert!(shown(&phone));
}

#[test]
fn the_mouse_can_try_controls_that_are_always_there() {
    let mut phone = Phone::new(true);
    phone.touch(&[]);
    phone.frame(&[], &[MOUSE], JUMP);
    assert_eq!(phone.seen.down, ["Space"]);
    phone.frame(&[], &[MOUSE], EMPTY);
    assert_eq!(phone.seen.down, ["Space"]);
    phone.frame(&[], &[], EMPTY);
    phone.frame(&[], &[MOUSE], BUTTON);
    assert_eq!(phone.seen.down, [MOUSE]);
}

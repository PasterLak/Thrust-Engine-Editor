use super::*;

#[test]
fn a_voice_is_heard_fades_when_stopped_and_ends() {
    let mut world = World::new(thrust_ecs::WorldLimits::default());
    let owner = world.spawn((Sound::default(),)).unwrap();
    let (sender, orders) = channel();
    let mut mixer = Mixer::new(orders, Flow::default());
    let data = [16_000i16; 500].map(i16::to_le_bytes).concat();
    let clip = Arc::new(Wave::read(wave::tests::wav(1, 16, 1, 1000, &data)).unwrap());
    let tape = Box::new(Tape::new(clip, 0.0, true));
    sender.send(Order::Start(owner, tape)).unwrap();
    sender.send(Order::Tune(owner, [1.0, 0.0], 1.0)).unwrap();
    let mut frames = [[0.0; 2]; 400];
    mixer.fill(&mut frames, 1000.0);
    assert!(frames[399][0] > 0.3 && frames[399][1] == 0.0);
    mixer.fill(&mut frames, 1000.0);
    assert!(frames[399][0] > 0.3, "a repeated sound goes on");
    sender.send(Order::Stop(owner)).unwrap();
    mixer.fill(&mut frames, 1000.0);
    assert!(frames[399][0] < 0.01 && mixer.voices.is_empty());
}

#[test]
fn a_sound_starts_anew_only_after_a_jump() {
    let known = Playing {
        at: 9.9,
        file: "a.ogg".into(),
        level: [1.0; 2],
        pace: 1.0,
        around: false,
    };
    let at = |at, again| Sound {
        file: "a.ogg".into(),
        at,
        again,
        ..Sound::default()
    };
    assert!(known.goes_on(&at(9.95, false), 10.0) && known.goes_on(&at(0.02, true), 10.0));
    assert!(!known.goes_on(&at(0.02, false), 10.0) && !known.goes_on(&at(4.0, true), 10.0));
    assert!(!known.goes_on(&at(0.02, true), 60.0));
}

#[test]
fn far_sounds_are_silent_and_sides_differ() {
    let ear = Ear {
        from: Vec3::ZERO,
        forward: Vec3::NEG_Z,
        right: Vec3::X,
    };
    let sound = Sound::default();
    assert_eq!(
        heard(&sound, Some(Vec3::X * 30.0), &ear, &Mix::default()),
        [0.0; 2]
    );
    let [left, right] = heard(&sound, Some(Vec3::X * 5.0), &ear, &Mix::default());
    assert!(right > left * 2.0);
    assert_eq!(heard(&sound, None, &ear, &Mix::default()), [1.0; 2]);
    let quiet = Mix {
        music: 0.5,
        ..Mix::default()
    };
    assert_eq!(heard(&sound, None, &ear, &quiet), [1.0; 2]);
    let song = Sound {
        music: true,
        ..Sound::default()
    };
    assert_eq!(heard(&song, None, &ear, &quiet), [0.5; 2]);
}

fn loudness(around: bool, wall: bool) -> [f32; 2] {
    let folder = std::env::temp_dir().join(format!("thrust-hall-{}-{around}-{wall}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let wave = |step: u32| (((step * 7919) % 1999) as i16 - 1000) * 12;
    let data: Vec<u8> = (0..24_000).flat_map(|step| wave(step).to_le_bytes()).collect();
    std::fs::write(folder.join("hum.wav"), wave::tests::wav(1, 16, 1, 24_000, &data)).unwrap();
    let mut world = World::new(thrust_ecs::WorldLimits::default());
    thrust_play::begin(&mut world).unwrap();
    world.insert_resource(Acoustics {
        around,
        ..Acoustics::default()
    });
    if wall {
        let body = thrust_play::Body {
            motion: thrust_play::Motion::Fixed,
            ..Default::default()
        };
        let place = Place {
            position: Vec3::X * 2.0,
            scale: Vec3::new(0.3, 30.0, 30.0),
            ..Place::default()
        };
        world.spawn((place, body, thrust_play::Look::default())).unwrap();
    }
    let hum = Sound {
        file: "hum.wav".into(),
        playing: true,
        again: true,
        ..Sound::default()
    };
    world.spawn((Place::at(Vec3::X * 4.0), hum)).unwrap();
    let mut physics = Physics::default();
    physics.step(&mut world, 1.0 / 60.0).unwrap();
    let ear = Ear {
        from: Vec3::ZERO,
        forward: Vec3::NEG_Z,
        right: Vec3::X,
    };
    let mut sounds = Sounds::new(&folder);
    sounds.record(true);
    while sounds.clip("hum.wav").is_none() {
        thread::yield_now();
    }
    let mut level = [0.0f32; 2];
    for frame in 0..90 {
        sounds.hear(&mut world, &ear, &physics).unwrap();
        for heard in sounds.recorded(400) {
            if frame > 45 {
                level = [0, 1].map(|side| level[side] + heard[side] * heard[side]);
            }
        }
    }
    std::fs::remove_dir_all(&folder).unwrap();
    level
}

#[test]
fn walls_dull_a_sound_only_when_the_scene_asks_for_it() {
    let [left, right] = loudness(true, false);
    assert!(right > left * 1.5, "{left} {right}");
    let behind = loudness(true, true);
    assert!(behind[1] < right * 0.25, "{behind:?} {right}");
    let (plain, hidden) = (loudness(false, false), loudness(false, true));
    assert!(
        (plain[1] - hidden[1]).abs() < plain[1] * 0.01,
        "{plain:?} {hidden:?}"
    );
}

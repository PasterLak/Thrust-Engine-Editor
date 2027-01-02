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

fn tone(folder: &Path, name: &str, pitch: f32) {
    let wave = |step: u32| ((step as f32 * pitch * std::f32::consts::TAU / 48_000.0).sin() * 8000.0) as i16;
    let data: Vec<u8> = (0..96_000).flat_map(|step| wave(step).to_le_bytes()).collect();
    std::fs::write(
        folder.join(name),
        whole(wave::tests::wav(1, 16, 1, 48_000, &data)),
    )
    .unwrap();
}

fn whole(mut file: Vec<u8>) -> Vec<u8> {
    let rest = file.len() as u32 - 8;
    file[4..8].copy_from_slice(&rest.to_le_bytes());
    file
}

fn share(frames: &[Frame], pitch: f32) -> f32 {
    let turn = |step: usize| step as f32 * pitch * std::f32::consts::TAU / 48_000.0;
    let parts = frames.iter().enumerate();
    let sums = parts.fold([0.0; 2], |sums, (step, frame)| {
        let (sin, cos) = turn(step).sin_cos();
        [sums[0] + frame[0] * sin, sums[1] + frame[0] * cos]
    });
    2.0 * sums[0].hypot(sums[1]) / frames.len() as f32
}

#[test]
fn a_score_brings_layers_in_changes_songs_and_steps_back_for_speech() {
    let folder = std::env::temp_dir().join(format!("thrust-score-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    tone(&folder, "calm.wav", 300.0);
    tone(&folder, "drums.wav", 700.0);
    tone(&folder, "fight.wav", 1100.0);
    std::fs::write(
        folder.join("words.wav"),
        wave::tests::wav(1, 16, 1, 48_000, &[0; 96_000]),
    )
    .unwrap();
    let mut world = World::new(thrust_ecs::WorldLimits::default());
    thrust_play::begin(&mut world).unwrap();
    world.insert_resource(Soundtrack {
        song: "calm.wav".into(),
        layer_2: "drums.wav".into(),
        glide: 0.05,
        fade: 0.1,
        ..Soundtrack::default()
    });
    let words = Sound {
        file: "words.wav".into(),
        speech: true,
        again: true,
        ..Sound::default()
    };
    let words = world.spawn((words,)).unwrap();
    let ear = Ear {
        from: Vec3::ZERO,
        forward: Vec3::NEG_Z,
        right: Vec3::X,
    };
    let (mut sounds, physics) = (Sounds::new(&folder), Physics::default());
    sounds.record(true);
    let mut listen = |world: &mut World, wanted: &dyn Fn([f32; 3]) -> bool| {
        let mut heard = [0.0; 3];
        for _ in 0..400 {
            sounds.hear(world, &ear, &physics).unwrap();
            let frames = sounds.recorded(4800);
            heard = [300.0, 700.0, 1100.0].map(|pitch| share(&frames, pitch));
            if wanted(heard) {
                break;
            }
            thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(wanted(heard), "{heard:?}");
        assert!(sounds.problems.is_empty(), "{:?}", sounds.problems);
    };
    listen(&mut world, &|[calm, drums, fight]| {
        calm > 0.2 && drums < 0.01 && fight < 0.01
    });
    world.resource_mut::<Soundtrack>().unwrap().level_2 = 1.0;
    listen(&mut world, &|[calm, drums, _]| calm > 0.2 && drums > 0.2);
    world.get_mut::<Sound>(words).unwrap().playing = true;
    listen(&mut world, &|[calm, ..]| (0.06..0.11).contains(&calm));
    world.get_mut::<Sound>(words).unwrap().playing = false;
    if let Some(mut score) = world.resource_mut::<Soundtrack>() {
        (score.song, score.layer_2) = ("fight.wav".into(), String::new());
    }
    listen(&mut world, &|[calm, drums, fight]| {
        calm < 0.01 && drums < 0.01 && fight > 0.2
    });
    world.resource_mut::<Soundtrack>().unwrap().song.clear();
    listen(&mut world, &|heard| heard.iter().all(|level| *level < 0.001));
    std::fs::remove_dir_all(&folder).unwrap();
}

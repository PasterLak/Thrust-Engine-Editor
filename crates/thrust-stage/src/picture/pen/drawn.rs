use super::super::rays::Rays;
use crate::flat::{Flat, Frame};
use crate::settings::Fineness;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use thrust_asset::{AssetStore, save_png};
use thrust_core::Result;
use thrust_core::math::{Vec2, Vec3};
use thrust_ecs::World;
use thrust_gl::{Environment, MaterialFlags, SceneDesc, View};
use thrust_platform::{GlConfig, GlContext, GlFlavor};
use thrust_play::{Figure, Lamp, Place, Space, Sprite, Text};
use thrust_render::Settings;

const SIZE: [u32; 2] = [1280, 720];

fn sprite(figure: Figure, color: Vec3, opacity: f32) -> Sprite {
    Sprite {
        figure,
        color,
        opacity,
        ..Sprite::default()
    }
}

fn place(at: [f32; 2], size: [f32; 2], turn: f32) -> Place {
    Place {
        position: Vec3::new(at[0], at[1], 0.0),
        rotation: Vec3::new(0.0, 0.0, turn.to_degrees()),
        scale: Vec3::new(size[0], size[1], 1.0),
    }
}

fn world(light: f32) -> Result<World> {
    let mut world = World::default();
    world.insert_resource(Space {
        flat: true,
        light,
        ..Space::default()
    });
    let figures = [Figure::Square, Figure::Circle, Figure::Triangle, Figure::Rounded];
    for (index, figure) in figures.into_iter().enumerate() {
        let x = index as f32 * 3.0 - 6.0;
        let red = Vec3::new(0.9, 0.3, 0.2);
        world.spawn((place([x, 3.0], [2.0, 2.0], 0.0), sprite(figure, red, 1.0)))?;
        world.spawn((place([x, 0.6], [2.4, 1.2], 0.5), sprite(figure, Vec3::ONE, 0.6)))?;
    }
    for index in 0..6 {
        let mut tile = sprite(Figure::Square, Vec3::ONE, 1.0);
        tile.picture = String::from("tile.png");
        tile.mirror = index % 2 == 1;
        let x = index as f32 * 1.237 - 6.0;
        world.spawn((place([x, -1.2], [1.237, 1.237], 0.0), tile))?;
    }
    let words = |words: &str| Text {
        words: words.to_owned(),
        ..Text::default()
    };
    world.spawn((
        place([0.0, -3.0], [1.0, 1.0], 0.0),
        words("Fjord & Äpfel 0123\nПривет, деревня!"),
    ))?;
    world.spawn((place([5.0, -2.5], [1.0, 1.0], 0.4), words("turned")))?;
    if light < 1.0 {
        world.spawn((
            place([-2.0, 1.0], [1.0, 1.0], 0.0),
            Lamp {
                reach: 6.0,
                ..Lamp::default()
            },
        ))?;
    }
    Ok(world)
}

fn painted(flat: &mut Flat, world: &mut World, frame: &Frame) -> Result<()> {
    let known = crate::eye::places(world)?;
    flat.sync(world, &known, frame, SIZE)?;
    for _ in 0..200 {
        if flat.collect() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    flat.sync(world, &known, frame, SIZE).map(|_| ())
}

fn root() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.cache/strokes");
    std::fs::create_dir_all(root.join("assets")).unwrap();
    root
}

#[test]
#[ignore = "needs a graphics card with ray tracing and the shader compiler"]
fn both_ways_draw_the_same_picture() {
    let root = root();
    let tile: Vec<u8> = (0..64 * 64)
        .flat_map(|index| [(index % 64 * 4) as u8, (index / 64 * 4) as u8, 90, 255])
        .collect();
    save_png(&root.join("assets/tile.png"), [64, 64], &tile).unwrap();
    let store = Arc::new(AssetStore::folder(&root, &root.join("cache")));
    let begun = std::time::Instant::now();
    let mut rays = Rays::new(SIZE, Fineness::default(), &store, Vec::new(), MaterialFlags::ALL).unwrap();
    println!(
        "the renderer is ready after {:.1} s",
        begun.elapsed().as_secs_f32()
    );
    rays.apply(Settings::simple()).unwrap();
    rays.load_scene(&SceneDesc::default(), &store).unwrap();
    rays.load_font(&root).unwrap();
    let context = GlContext::offscreen(GlConfig {
        flavor: GlFlavor::Desktop,
        debug: false,
        vertical_sync: false,
    });
    let mut old = Flat::new(Some(context.unwrap()), &root).unwrap();
    let mut new = Flat::new(None, &root).unwrap();
    let frame = Frame {
        middle: Vec2::ZERO,
        half: Vec2::new(8.0, 4.5),
        game: true,
        only_screen: false,
        anchors: true,
        glass: (Vec2::ZERO, 0.9),
    };
    let view = View {
        eye: Vec3::Y,
        forward: Vec3::NEG_Z,
        vertical_fov: 1.0,
        time: 0.0,
        delta: 0.0,
        reset: true,
        debug: 0,
    };
    for (name, light) in [("day", 1.0), ("night", 0.25)] {
        let mut world = world(light).unwrap();
        let back = Some(Vec3::new(0.2, 0.3, 0.4));
        painted(&mut old, &mut world, &frame).unwrap();
        old.draw(&frame, SIZE, back).unwrap();
        let before = old.read(SIZE).unwrap();
        painted(&mut new, &mut world, &frame).unwrap();
        rays.lay(new.strokes(&frame, SIZE, back), &new.pixels()).unwrap();
        rays.pen.draw(rays.renderer.sheet());
        rays.render(&view, &Environment::default()).unwrap();
        let after = rays.read_picture().unwrap();
        for (way, pixels) in [("gl", &before), ("vulkan", &after)] {
            save_png(&root.join(format!("{name} {way}.png")), SIZE, pixels).unwrap();
        }
        let pairs = before.as_chunks::<4>().0.iter().zip(after.as_chunks::<4>().0);
        let away = pairs.map(|(one, two)| {
            (0..3)
                .map(|part| one[part].abs_diff(two[part]))
                .max()
                .unwrap_or(0)
        });
        let away: Vec<_> = away.collect();
        let mean = away.iter().map(|away| f64::from(*away)).sum::<f64>() / away.len() as f64;
        let far = away.iter().filter(|away| **away > 48).count() as f64 / away.len() as f64;
        println!("{name}: mean {mean:.2}, far {:.2}%", far * 100.0);
        assert!(mean < 3.0 && far < 0.03, "{name}: {mean} {far}");
    }
}

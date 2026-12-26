use super::*;
use image::{Rgba, RgbaImage};
use std::path::PathBuf;

fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("thrust-tiled-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("in/art")).unwrap();
    folder
}

fn shade(id: u32, x: u32, y: u32) -> Rgba<u8> {
    Rgba([id as u8 * 20 + 10, x as u8 * 50, y as u8 * 50, 255])
}

fn sheet(file: &Path, gap: u32) {
    let side = gap + 3 * (4 + gap) - gap;
    let mut picture = RgbaImage::new(side, side);
    for id in 0..9 {
        for (x, y) in (0..4).flat_map(|x| (0..4).map(move |y| (x, y))) {
            let from = [id % 3, id / 3].map(|at| gap + at * (4 + gap));
            picture.put_pixel(from[0] + x, from[1] + y, shade(id, x, y));
        }
    }
    picture.save(file).unwrap();
}

const SET: &str = r#"<tileset name="ground" tilewidth="4" tileheight="4" tilecount="9" columns="3" GAPS>
<image source="art/ground.png"/>
<tile id="0"><objectgroup><object x="0" y="0" width="4" height="4"/></objectgroup></tile>
<tile id="1"><objectgroup><object x="0" y="4"><polygon points="0,0 4,0 4,-4"/></object></objectgroup></tile>
<tile id="6"><animation><frame tileid="6" duration="200"/><frame tileid="7" duration="200"/></animation></tile>
</tileset>"#;

fn thing<'a>(chart: &'a Chart, name: &str) -> &'a Thing {
    chart.things.iter().find(|thing| thing.name() == name).unwrap()
}

#[test]
fn a_map_comes_with_its_layers_objects_and_tiles() {
    let root = folder("plain");
    sheet(&root.join("in/art/ground.png"), 0);
    std::fs::write(root.join("in/ground.tsx"), SET.replace("GAPS", "")).unwrap();
    let map = r##"<map orientation="orthogonal" width="4" height="2" tilewidth="4" tileheight="4" infinite="0">
<tileset firstgid="1" source="ground.tsx"/>
<group name="far" opacity="0.5"><layer name="back" width="4" height="2" visible="0"><data encoding="csv">0,0,0,0,
0,5,7,0</data></layer></group>
<layer name="floor" width="4" height="2"><data encoding="csv">0,0,2,0,1,1,1,1</data></layer>
<objectgroup name="things">
<object id="1" name="hero" gid="3" x="4" y="4" width="4" height="4"/>
<object id="2" name="exit" x="8" y="0" width="8" height="4"/>
<object id="3" name="start" x="2" y="2"><point/></object>
<object id="4" x="0" y="0"><polyline points="0,0 4,4"/></object>
</objectgroup></map>"##;
    std::fs::write(root.join("in/land.tmx"), map).unwrap();
    let chart = bring(
        &root.join("in/land.tmx"),
        &root.join("assets"),
        "tiles/land".into(),
    )
    .unwrap();
    assert_eq!((chart.layers, chart.missed, chart.things.len()), (3, 1, 7));
    assert_eq!(
        chart.things[0].parts["Place"]["position"],
        json!([-2.0, 1.0, 0.0])
    );
    let floor = &thing(&chart, "floor").parts;
    assert_eq!(floor["Tiles"]["map"], "..1\n0000");
    assert_eq!(floor["Tiles"]["picture"], "tiles/land/ground.png");
    assert_eq!(floor["Tiles"]["layer"], -1);
    assert!(floor["Tiles"]["kinds"].as_str().unwrap().starts_with("#/.."));
    assert_eq!(floor["Body"]["motion"], "Fixed");
    let back = &thing(&chart, "back").parts;
    assert_eq!(back["Tiles"]["map"], "46");
    assert_eq!(
        (&back["Tiles"]["hidden"], &back["Tiles"]["opacity"]),
        (&json!(true), &json!(0.5))
    );
    assert_eq!(back["Place"]["position"], json!([1.0, -1.0, 0.0]));
    assert_eq!(back["Tiles"]["speed"], 5.0);
    assert_eq!(back["Tiles"]["moving"], "1111112");
    assert!(!back.contains_key("Body"));
    let hero = &thing(&chart, "hero").parts;
    assert_eq!(
        (&hero["Sprite"]["frame"], &hero["Sprite"]["layer"]),
        (&json!(2), &json!(0))
    );
    assert_eq!(hero["Place"]["position"], json!([1.5, -0.5, 0.0]));
    let exit = &thing(&chart, "exit").parts;
    assert_eq!(exit["Place"]["scale"], json!([2.0, 1.0, 1.0]));
    assert_eq!(exit["Place"]["position"], json!([3.0, -0.5, 0.0]));
    assert!(root.join("assets/tiles/land/ground.png").is_file());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn turned_tiles_and_gaps_get_a_picture_of_their_own() {
    let root = folder("gaps");
    sheet(&root.join("in/art/ground.png"), 1);
    let own = SET.replace("GAPS", r#"firstgid="1" margin="1" spacing="1""#);
    let gids = [
        2u32 | 0x8000_0000,
        2 | 0x4000_0000,
        2 | 0x2000_0000,
        2 | 0xA000_0000,
    ];
    let gids = gids.map(|gid| gid.to_string()).join(",");
    let map = format!(
        r#"<map infinite="1" tilewidth="4" tileheight="4">{own}<layer name="own"><data encoding="csv">
<chunk x="-16" y="-4" width="2" height="2">{gids}</chunk></data></layer></map>"#
    );
    std::fs::write(root.join("in/a.tmx"), map).unwrap();
    let chart = bring(&root.join("in/a.tmx"), &root.join("assets"), "tiles/a".into()).unwrap();
    let layer = &thing(&chart, "own").parts;
    assert_eq!(layer["Place"]["position"], json!([-16.0, 4.0, 0.0]));
    let drawn = image::open(root.join("assets/tiles/a/ground-tiles.png"))
        .unwrap()
        .into_rgba8();
    assert_eq!(drawn.dimensions(), (12, 20));
    let map = layer["Tiles"]["map"].as_str().unwrap();
    let cells: Vec<_> = Tiles::cells(map).map(|(_, cell)| cell).collect();
    let shown = |index: usize, x: u32, y: u32| {
        let cell = cells[index];
        *drawn.get_pixel(cell % 3 * 4 + x, cell / 3 * 4 + y)
    };
    assert_eq!(*drawn.get_pixel(4, 0), shade(1, 0, 0));
    assert_eq!(shown(0, 0, 1), shade(1, 3, 1));
    assert_eq!(shown(1, 1, 0), shade(1, 1, 3));
    assert_eq!(shown(2, 3, 1), shade(1, 1, 3));
    assert_eq!(shown(3, 0, 1), shade(1, 1, 3));
    let kinds = layer["Tiles"]["kinds"].as_str().unwrap();
    let kind = |index: usize| thrust_play::TileKind::of(kinds, cells[index]);
    assert_eq!(kind(0), thrust_play::TileKind::Falling);
    assert_eq!(kind(2), thrust_play::TileKind::Solid);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn other_maps_are_refused_in_plain_words() {
    let root = folder("wrong");
    let file = root.join("in/a.tmx");
    for (text, words) in [
        ("<map orientation=\"isometric\"/>", "only orthogonal"),
        ("nothing", "not a Tiled file"),
        (
            "<map><tileset firstgid=\"1\" source=\"gone.tsx\"/></map>",
            "gone.tsx",
        ),
    ] {
        std::fs::write(&file, text).unwrap();
        let error = bring(&file, &root, "x".into()).unwrap_err();
        assert!(error.to_string().contains(words), "{error}");
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_tile_that_the_set_does_not_have_is_left_out() {
    let root = folder("beyond");
    sheet(&root.join("in/art/ground.png"), 0);
    std::fs::write(root.join("in/ground.tsx"), SET.replace("GAPS", "")).unwrap();
    let map = r#"<map orientation="orthogonal" width="2" height="1" tilewidth="4" tileheight="4">
<tileset firstgid="1" source="ground.tsx"/>
<layer name="floor" width="2" height="1"><data encoding="csv">2,30</data></layer></map>"#;
    std::fs::write(root.join("in/land.tmx"), map).unwrap();
    let assets = root.join("assets");
    let chart = bring(&root.join("in/land.tmx"), &assets, "tiles/land".into()).unwrap();
    assert_eq!((chart.missed, chart.things.len()), (1, 2));
    assert_eq!(thing(&chart, "floor").parts["Tiles"]["map"], "1");
    std::fs::remove_dir_all(&root).unwrap();
}

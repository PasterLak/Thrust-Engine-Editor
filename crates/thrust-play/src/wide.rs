use crate::part;

pub const TRAITS: [&str; 43] = [
    "foliage",
    "grass",
    "needles",
    "birch",
    "moss",
    "terrain",
    "blended",
    "tarmac",
    "tiles",
    "puddles",
    "sea",
    "wet",
    "drip",
    "relief",
    "weathered",
    "tinted",
    "turns",
    "aged",
    "rusted",
    "paint",
    "lacquer",
    "varnish",
    "gilded",
    "cloth",
    "fabric",
    "thin",
    "sheer",
    "skin",
    "wax",
    "glass",
    "pane",
    "film",
    "window",
    "lamp",
    "glow",
    "flame",
    "ink",
    "pit",
    "web",
    "veil",
    "shell",
    "portal",
    "packed",
];

pub struct Scatter {
    pub file: String,
}
part!(Scatter { file: String::new() });

pub struct Decals {
    pub file: String,
}
part!(Decals { file: String::new() });

pub struct Profile {
    pub file: String,
}
part!(Profile { file: String::new() });

pub struct Lens {
    pub picture: String,
}
part!(Lens {
    picture: String::new()
});

pub struct Rooms {
    pub file: String,
    pub light: String,
}
part!(Rooms {
    file: String::new(),
    light: String::new()
});

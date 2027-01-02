use crate::resource;

#[derive(Clone, PartialEq, Debug)]
pub struct Soundtrack {
    pub song: String,
    pub volume: f32,
    pub layer_2: String,
    pub level_2: f32,
    pub layer_3: String,
    pub level_3: f32,
    pub layer_4: String,
    pub level_4: f32,
    pub glide: f32,
    pub again: bool,
    pub fade: f32,
    pub on_bar: bool,
    pub bar: f32,
    pub speech: f32,
}
resource!(Soundtrack {
    song: String::new(),
    volume: 1.0,
    layer_2: String::new(),
    level_2: 0.0,
    layer_3: String::new(),
    level_3: 0.0,
    layer_4: String::new(),
    level_4: 0.0,
    glide: 1.0,
    again: true,
    fade: 1.5,
    on_bar: false,
    bar: 2.0,
    speech: 0.35,
});

impl Soundtrack {
    pub fn layers(&self) -> [(&str, f32); 4] {
        [
            (&self.song, 1.0),
            (&self.layer_2, self.level_2),
            (&self.layer_3, self.level_3),
            (&self.layer_4, self.level_4),
        ]
    }
}

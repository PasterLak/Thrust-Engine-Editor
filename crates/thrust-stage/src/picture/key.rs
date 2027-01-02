use thrust_play::{Look, Shape};

#[derive(Clone, PartialEq, Eq, Hash)]
pub(crate) struct Key {
    shape: Shape,
    model: String,
    texture: String,
    material: String,
    edition: u32,
    numbers: [u32; 7],
}

fn numbers(look: &Look) -> [u32; 7] {
    if !look.material.is_empty() {
        return [0; 7];
    }
    let [red, green, blue] = look.color.to_array();
    [
        red,
        green,
        blue,
        look.roughness,
        look.metal,
        look.glow,
        look.tiles,
    ]
    .map(f32::to_bits)
}

fn texture(look: &Look) -> &str {
    if look.material.is_empty() {
        &look.texture
    } else {
        ""
    }
}

impl Key {
    pub(crate) fn of(look: &Look, edition: u32) -> Self {
        Self {
            shape: look.shape,
            model: look.model.clone(),
            texture: texture(look).to_owned(),
            material: look.material.clone(),
            edition,
            numbers: numbers(look),
        }
    }

    pub(crate) fn edition(&self) -> u32 {
        self.edition
    }

    pub(crate) fn is_of(&self, model: &str) -> bool {
        self.model == model
    }

    pub(crate) fn fits(&self, look: &Look, edition: u32) -> bool {
        self.shape == look.shape
            && self.edition == edition
            && self.numbers == numbers(look)
            && self.model == look.model
            && self.texture == texture(look)
            && self.material == look.material
    }
}

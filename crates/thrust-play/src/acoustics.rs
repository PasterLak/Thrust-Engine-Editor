use crate::resource;
use thrust_reflect::reflect;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Wall {
    Nothing,
    Stone,
    Brick,
    Plaster,
    Wood,
    Glass,
    Cloth,
}
reflect!(
    enum Wall {
        Nothing,
        Stone,
        Brick,
        Plaster,
        Wood,
        Glass,
        Cloth,
    }
);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Acoustics {
    pub around: bool,
    pub walls: Wall,
}
resource!(Acoustics {
    around: false,
    walls: Wall::Plaster,
});

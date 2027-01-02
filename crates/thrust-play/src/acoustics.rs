use crate::resource;
use thrust_reflect::reflect;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum WallStuff {
    Nothing,
    Stone,
    Brick,
    Plaster,
    Wood,
    Glass,
    Cloth,
}
reflect!(
    enum WallStuff {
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
    pub walls: WallStuff,
}
resource!(Acoustics {
    around: false,
    walls: WallStuff::Plaster,
});

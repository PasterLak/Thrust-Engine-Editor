use crate::resource;
use thrust_reflect::reflect;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Turned {
    Free,
    Landscape,
    Portrait,
}
reflect!(
    enum Turned {
        Free,
        Landscape,
        Portrait,
    }
);

#[derive(Clone, PartialEq, Debug)]
pub struct Phone {
    pub here: bool,
    pub turned: Turned,
}
resource!(Phone {
    here: false,
    turned: Turned::Free,
});

use crate::resource;
use thrust_reflect::reflect;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum WindowMode {
    Project,
    Full,
    Framed,
}
reflect!(
    enum WindowMode {
        Project,
        Full,
        Framed,
    }
);

pub struct Monitor {
    pub mode: WindowMode,
    pub most_frames: u32,
}
resource!(Monitor {
    mode: WindowMode::Project,
    most_frames: 0,
});

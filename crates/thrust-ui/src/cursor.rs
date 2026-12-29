#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Cursor {
    #[default]
    Arrow,
    Hand,
    Text,
    Wide,
    High,
    Move,
    Plus,
}

impl Cursor {
    pub fn name(self) -> &'static str {
        match self {
            Self::Arrow => "arrow",
            Self::Hand => "hand",
            Self::Text => "text",
            Self::Wide => "wide",
            Self::High => "high",
            Self::Move => "move",
            Self::Plus => "plus",
        }
    }
}

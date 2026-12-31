use super::Desk;
use std::path::{Path, PathBuf};
use thrust_ui::engine_parts::{Look, Memory, Tree};
use thrust_ui::{Rect, Theme, Ui};

const NARROW: f32 = 760.0;
const SCALE: f32 = 0.75;

#[derive(Default)]
pub struct Menus {
    of: (PathBuf, u64),
    tree: Option<Result<Tree, String>>,
    memory: Memory,
}

pub fn is_menu(path: &Path) -> bool {
    path.extension().is_some_and(|end| end.eq_ignore_ascii_case("ui"))
}

impl Menus {
    fn read(&mut self, path: &Path, edition: u64, text: &str) {
        if self.tree.is_some() && self.of.0 == path && self.of.1 == edition {
            return;
        }
        if self.of.0 != path {
            self.memory = Memory::default();
        }
        self.of = (path.to_owned(), edition);
        self.tree = Some(Tree::load(text).map_err(|error| error.message));
    }

    pub fn describe(&self) -> serde_json::Value {
        match &self.tree {
            Some(Ok(tree)) => serde_json::json!({ "nodes": tree.len(), "text": tree.save() }),
            Some(Err(message)) => serde_json::json!({ "error": message }),
            None => serde_json::Value::Null,
        }
    }
}

pub fn preview(ui: &mut Ui, desk: &mut Desk, rest: &mut Rect) {
    let Some(page) = desk.pages.get(desk.shown).filter(|page| is_menu(&page.path)) else {
        desk.menus.tree = None;
        return;
    };
    desk.menus.read(&page.path, page.text.edition, &page.text.text);
    let beside = rest.w > NARROW;
    let mut own = if beside {
        rest.take_right((rest.w * 0.5).round())
    } else {
        rest.take_bottom((rest.h * 0.5).round())
    };
    let edge = if beside {
        own.take_left(1.0)
    } else {
        own.take_top(1.0)
    };
    ui.draw.fill(edge, 0.0, Theme::edge());
    let menus = &mut desk.menus;
    match &mut menus.tree {
        Some(Ok(tree)) => {
            let look = Look {
                scale: SCALE,
                ..Look::default()
            };
            ui.guest("menu-preview", own, (&mut menus.memory, look), |ui| tree.show(ui));
        }
        Some(Err(message)) => {
            let place = own.inset(16.0, 16.0).take_top(24.0);
            ui.draw.label(place, message, Theme::SIZE, Theme::bad(), 0.0);
        }
        None => {}
    }
}

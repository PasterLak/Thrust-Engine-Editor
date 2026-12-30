mod brush;

use crate::eye::{Known, matrix_of};
use crate::flat::{self, Flat, Frame, Item, Stroke, font_bytes};
use crate::picture::Show;
use brush::Brush;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use thrust_core::Result;
use thrust_core::math::{Vec2, Vec3};
use thrust_ecs::{Entity, World};
use thrust_play::{Thing, Widget, WorldPanel};
use thrust_scene::{Board as Sheet, Canvas};

const MOST: usize = 24;
const EACH_FRAME: usize = 3;
const BEFORE: f32 = 0.08;
const BEHIND: f32 = 0.05;

struct Shown {
    slot: usize,
    canvas: Canvas,
    strokes: Vec<Stroke>,
    items: Vec<Item>,
    laid: Option<Sheet>,
    drawn: bool,
}

pub struct Boards {
    flat: Option<Flat>,
    brush: Brush,
    font: Option<Vec<u8>>,
    shown: HashMap<Entity, Shown>,
    turn: usize,
    edition: u32,
}

#[derive(Clone, Copy, PartialEq)]
pub struct Aim {
    pub board: Entity,
    pub away: f32,
    pub depth: f32,
    pub frame: Frame,
    pub cursor: [f32; 2],
}

fn frame_of(board: &WorldPanel) -> Frame {
    Frame {
        half: Vec2::from(board.size()) * 0.5,
        only_screen: false,
        anchors: false,
        ..Frame::screen([1; 2])
    }
}

fn metres(sheet: &Sheet) -> [f32; 2] {
    let axes = sheet.transform.matrix3;
    let length = |axis: thrust_core::math::Vec3A, side: f32| {
        let long = axis.length() * side;
        if long.is_finite() { long } else { 0.0 }
    };
    [
        length(axes.x_axis, sheet.size[0]),
        length(axes.y_axis, sheet.size[1]),
    ]
}

fn sheet_of(world: &World, places: &Known, entity: Entity) -> Option<Sheet> {
    let board = world.get::<WorldPanel>(entity)?;
    Some(Sheet {
        transform: matrix_of(world, places, entity),
        size: board.size(),
        opacity: board.opacity.clamp(0.0, 1.0),
    })
}

fn cursor_on(sheet: &Sheet, point: Vec3) -> [f32; 2] {
    [point.x / sheet.size[0] + 0.5, 0.5 - point.y / sheet.size[1]]
}

fn is_inside(cursor: [f32; 2]) -> bool {
    cursor.iter().all(|part| (0.0..=1.0).contains(part))
}

pub fn list(world: &mut World) -> Result<Vec<Entity>> {
    crate::widgets::all::<WorldPanel>(world)
}

fn families(
    world: &mut World,
    places: &Known,
    boards: &[Entity],
) -> Result<HashMap<Entity, HashSet<Entity>>> {
    let mut found: HashMap<Entity, HashSet<Entity>> =
        boards.iter().map(|board| (*board, HashSet::new())).collect();
    for entity in crate::widgets::all::<Thing>(world)? {
        let mut above = crate::widgets::above(world, places, entity).into_iter();
        if let Some(own) = above.find(|own| found.contains_key(own))
            && let Some(family) = found.get_mut(&own)
        {
            family.insert(entity);
        }
    }
    Ok(found)
}

pub fn aim(
    world: &mut World,
    places: &Known,
    (from, way): (Vec3, Vec3),
    finger: Option<Vec3>,
) -> Result<Option<Aim>> {
    let mut best: Option<Aim> = None;
    for entity in list(world)? {
        let Some(sheet) = sheet_of(world, places, entity).filter(|sheet| sheet.opacity > 0.0) else {
            continue;
        };
        let Some(board) = world.get::<WorldPanel>(entity) else {
            continue;
        };
        let back = sheet.transform.inverse();
        if !back.is_finite() {
            continue;
        }
        let size = Vec3::from(sheet.transform.matrix3.z_axis).length();
        let mut met = |away: f32, depth: f32, point: Vec3| {
            let cursor = cursor_on(&sheet, point);
            if is_inside(cursor) && best.is_none_or(|best| away < best.away) {
                best = Some(Aim {
                    board: entity,
                    away,
                    depth,
                    frame: frame_of(board),
                    cursor,
                });
            }
        };
        if let Some(tip) = finger.map(|tip| back.transform_point3(tip)) {
            let depth = tip.z * size;
            if depth > -BEHIND && depth < BEFORE {
                met(0.0, depth, tip);
            }
        }
        let (start, along) = (back.transform_point3(from), back.transform_vector3(way));
        if start.z > 0.0 && along.z < -1e-5 {
            let share = -start.z / along.z;
            let away = share * way.length();
            if away <= board.reach {
                met(away, f32::MAX, start + along * share);
            }
        }
    }
    Ok(best)
}

impl Boards {
    pub fn new() -> Self {
        Self {
            flat: None,
            brush: Brush::default(),
            font: None,
            shown: HashMap::new(),
            turn: 0,
            edition: 0,
        }
    }

    pub fn pick(&self, aim: &Aim, fits: impl Fn(Entity) -> bool) -> Option<Entity> {
        let shown = self.shown.get(&aim.board)?;
        let point = aim.frame.point(aim.cursor);
        flat::pick(&shown.items, point.extend(0.0), fits)
    }

    pub fn spots(&self, aim: &Aim) -> impl Iterator<Item = Widget> + '_ {
        let point: Vec2 = aim.frame.point(aim.cursor);
        let items = self.shown.get(&aim.board).map_or(&[][..], |shown| &shown.items);
        flat::spots(items, point)
    }

    #[cfg(feature = "live")]
    pub fn assets_changed(&mut self, touched: &[&str]) {
        if let Some(flat) = &mut self.flat {
            flat.assets_changed(touched);
        }
        self.brush.forget();
    }

    #[cfg(feature = "live")]
    pub fn attend(&mut self, near: Option<Entity>) {
        if let Some(flat) = &mut self.flat {
            flat.near = near;
        }
    }

    pub fn collect(&mut self, problems: &mut Vec<String>) -> bool {
        let Some(flat) = &mut self.flat else {
            return false;
        };
        let changed = flat.collect();
        problems.append(&mut flat.problems);
        changed
    }

    pub fn sync(
        &mut self,
        world: &mut World,
        places: &Known,
        (show, root): (&mut Show, &Path),
        (eye, all): (Vec3, bool),
    ) -> Result<HashSet<Entity>> {
        let boards = list(world)?;
        if boards.is_empty() && self.shown.is_empty() {
            return Ok(HashSet::new());
        }
        if self.edition != show.screens.edition() {
            self.edition = show.screens.edition();
            self.shown.clear();
        }
        let mut near: Vec<(f32, Entity, Sheet)> = Vec::new();
        for entity in &boards {
            let Some(sheet) = sheet_of(world, places, *entity) else {
                continue;
            };
            let away = eye - Vec3::from(sheet.transform.translation);
            let faces = away.dot(sheet.transform.matrix3.z_axis.into()) > 0.0;
            if sheet.opacity > 0.0 && faces && sheet.transform.is_finite() {
                near.push((away.length_squared(), *entity, sheet));
            }
        }
        near.sort_by(|one, two| one.0.total_cmp(&two.0));
        near.truncate(MOST);
        let kept: HashSet<_> = near.iter().map(|(_, entity, _)| *entity).collect();
        for (_, shown) in self.shown.extract_if(|entity, _| !kept.contains(entity)) {
            show.lift_board(shown.slot)?;
        }
        let mut families = families(world, places, &boards)?;
        let inside = families.values().flatten().copied().collect();
        let mut cut = places.clone();
        cut.retain(|_, entity| !families.contains_key(entity));
        self.turn = self.turn.wrapping_add(EACH_FRAME);
        let count = near.len().max(1);
        for (index, (_, entity, sheet)) in near.into_iter().enumerate() {
            let fresh = !self.shown.contains_key(&entity);
            let over = world.get::<WorldPanel>(entity).is_some_and(|board| board.over);
            let turn = (index + count - self.turn % count) % count < EACH_FRAME;
            if all || fresh || turn || over {
                let family = families.remove(&entity).unwrap_or_default();
                self.write(world, (&cut, root), (entity, &sheet), family, show)?;
            }
            if let Some(shown) = self.shown.get_mut(&entity)
                && shown.laid != Some(sheet)
            {
                show.lay_board(shown.slot, sheet)?;
                shown.laid = Some(sheet);
            }
        }
        Ok(inside)
    }

    fn write(
        &mut self,
        world: &mut World,
        (places, root): (&Known, &Path),
        (entity, sheet): (Entity, &Sheet),
        family: HashSet<Entity>,
        show: &mut Show,
    ) -> Result<()> {
        let Some((frame, size)) = world
            .get::<WorldPanel>(entity)
            .map(|board| (frame_of(board), board.pixels(metres(sheet))))
        else {
            return Ok(());
        };
        let flat = match &mut self.flat {
            Some(flat) => flat,
            None => self.flat.insert(Flat::new(None, root)?),
        };
        flat.only = Some(family);
        flat.sync(world, places, &frame, size)?;
        let strokes = flat.strokes(&frame, size, None);
        let items = flat.hand_over();
        let same = |shown: &Shown| shown.canvas.size == size;
        if !self.shown.get(&entity).is_some_and(same) {
            let slot = match self.shown.remove(&entity) {
                Some(shown) => shown.slot,
                None => match show.lend_board() {
                    Some(slot) => slot,
                    None => return Ok(()),
                },
            };
            let font = self
                .font
                .get_or_insert_with(|| font_bytes(root).unwrap_or_default());
            let canvas = if font.is_empty() {
                Canvas::blank(size)
            } else {
                Canvas::new(font, size)?
            };
            let shown = Shown {
                slot,
                canvas,
                strokes: Vec::new(),
                items: Vec::new(),
                laid: None,
                drawn: false,
            };
            self.shown.insert(entity, shown);
        }
        let Some(shown) = self.shown.get_mut(&entity) else {
            return Ok(());
        };
        shown.items = items;
        let rows = if shown.drawn {
            brush::changed(&shown.strokes, &strokes, size[1])
        } else {
            Some([0, size[1]])
        };
        shown.strokes = strokes;
        if let Some(rows) = rows {
            self.brush
                .paint(&mut shown.canvas, rows, &shown.strokes, &flat.pixels());
            show.paint_board(shown.slot, &shown.canvas)?;
            shown.drawn = true;
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "boards/tests.rs"]
mod tests;

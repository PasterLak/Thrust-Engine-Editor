mod bars;
mod bubbles;
mod gadgets;
mod gpu;
mod letters;
pub use letters::font_bytes;
mod lists;
mod pictures;
mod polygon;
mod scenery;
mod sheets;
mod sparks;
mod strands;
mod strokes;
mod talk;
mod umbra;

use crate::eye::{Eye, camera_height, matrix_of};
use crate::language::spoken;
use crate::solids::Solids;
use gpu::{Gpu, Mood, Quad};
use letters::Letters;
pub use pictures::Pixels;
use pictures::{Pictures, Shown};
use std::collections::HashSet;
use std::path::Path;
pub use strokes::{Ink, Stroke};
use thrust_core::math::{Affine3A, Vec2, Vec3};
use thrust_core::{Error, Result};
use thrust_ecs::{Entity, World};
use thrust_platform::GlContext;
use thrust_play::{
    Align, Backdrop, Bar, Choice, Clock, Field, Figure, Gauge, Laid, Menu, Polygon, Press, Rows, SCREEN,
    Space, Sparks, Speech, Sprite, Text, Tiles, Tip, Toggle, Widget, inside_of, wrapped,
};
use thrust_scene::Canvas;

const TOP: i32 = i32::MAX;
const LINE: f32 = 1.2;
const LIST_CORNER: f32 = 0.35;
const GAP: f32 = 0.4;
const PLAIN: f32 = 0.0;
const CIRCLE: f32 = 1.0;
const PICTURE: f32 = 3.0;
const LETTER: f32 = 4.0;
const ROUND: f32 = 5.0;
const BRIGHT: f32 = 16.0;
const MISSING: [f32; 4] = [1.0, 1.0, 1.0, 0.25];

struct Piece {
    layer: i32,
    page: u32,
    foot: f32,
    quad: Quad,
}

#[cfg_attr(not(feature = "live"), allow(dead_code))]
pub struct Item {
    entity: Entity,
    matrix: Affine3A,
    low: Vec2,
    high: Vec2,
    layer: i32,
    cells: Option<String>,
    corners: Vec<Vec2>,
}

pub struct Flat {
    gpu: Option<Gpu>,
    letters: Letters,
    pictures: Pictures,
    pieces: Vec<Piece>,
    mood: Mood,
    solids: Solids,
    items: Vec<Item>,
    quads: Vec<Quad>,
    runs: usize,
    begun: std::time::Instant,
    entries: gadgets::Entries,
    pub near: Option<Entity>,
    pub only: Option<HashSet<Entity>>,
    pub without: HashSet<Entity>,
    pub problems: Vec<String>,
}

#[derive(Clone, Copy, PartialEq)]
pub struct Frame {
    pub middle: Vec2,
    pub half: Vec2,
    pub game: bool,
    pub only_screen: bool,
    pub anchors: bool,
    pub glass: (Vec2, f32),
}

impl Frame {
    pub fn of(eye: &Eye, size: [u32; 2], game: bool) -> Self {
        let high = eye.from.z.abs().max(0.05) * (eye.angle * 0.5).tan();
        let wide = high * size[0] as f32 / size[1].max(1) as f32;
        Self {
            middle: eye.from.truncate(),
            half: Vec2::new(wide, high),
            game,
            only_screen: false,
            anchors: true,
            glass: if game {
                (eye.from.truncate(), high.min(wide) / (SCREEN * 0.5))
            } else {
                (Vec2::ZERO, 1.0)
            },
        }
    }

    #[cfg(feature = "live")]
    pub fn behind(self, eye: Option<Eye>, size: [u32; 2]) -> Self {
        let game = eye.map(|eye| Self::of(&eye, size, true));
        Self {
            glass: game.map_or(self.glass, |game| game.glass),
            ..self
        }
    }

    pub fn point(&self, cursor: [f32; 2]) -> Vec2 {
        let side = Vec2::new(cursor[0] * 2.0 - 1.0, 1.0 - cursor[1] * 2.0);
        self.middle + side * self.half
    }

    pub fn screen(size: [u32; 2]) -> Self {
        Self {
            middle: Vec2::ZERO,
            half: thrust_play::half_screen(size[0] as f32, size[1] as f32),
            game: true,
            only_screen: true,
            anchors: true,
            glass: (Vec2::ZERO, 1.0),
        }
    }
}

fn held(gpu: &mut Option<Gpu>) -> Result<&mut Gpu> {
    gpu.as_mut()
        .ok_or_else(|| Error::new("flat.gl", "OpenGL is not open"))
}

fn quad(
    matrix: &Affine3A,
    center: Vec2,
    half: Vec2,
    traits: [f32; 2],
    source: [f32; 4],
    color: [f32; 4],
) -> Quad {
    let across = matrix.transform_vector3(Vec3::X * half.x);
    let up = matrix.transform_vector3(Vec3::Y * half.y);
    let place = matrix.transform_point3(center.extend(0.0));
    Quad {
        axes: [across.x, across.y, up.x, up.y],
        place: [place.x, place.y, traits[0], traits[1]],
        source,
        color,
    }
}

impl Flat {
    pub fn new(context: Option<GlContext>, root: &Path) -> Result<Self> {
        Ok(Self {
            gpu: context.map(Gpu::new).transpose()?,
            letters: Letters::new(root)?,
            pictures: Pictures::new(root)?,
            pieces: Vec::new(),
            mood: Mood {
                light: 1.0,
                places: Vec::new(),
                colors: Vec::new(),
                shade: Vec::new(),
            },
            solids: Solids::default(),
            items: Vec::new(),
            quads: Vec::new(),
            runs: 0,
            begun: std::time::Instant::now(),
            entries: gadgets::Entries::default(),
            near: None,
            only: None,
            without: HashSet::new(),
            problems: Vec::new(),
        })
    }

    #[cfg(feature = "live")]
    pub fn assets_changed(&mut self, touched: &[&str]) {
        self.pictures.renew(touched);
    }

    #[cfg(feature = "live")]
    pub fn set_ways(&mut self, value: &serde_json::Value) -> Result<()> {
        self.pictures.set_ways(value, self.gpu.as_ref())
    }

    pub fn collect(&mut self) -> bool {
        self.pictures.collect(self.gpu.as_ref(), &mut self.problems)
    }

    fn cell(&mut self, picture: &str, [column, row]: [u32; 2], [columns, rows]: [u32; 2]) -> Option<Shown> {
        let shown = self.pictures.get(picture)?;
        let size = Vec2::new(shown.size[0] as f32, shown.size[1] as f32);
        let cell = Vec2::new(1.0 / columns.max(1) as f32, 1.0 / rows.max(1) as f32);
        let from = Vec2::new(column as f32, row as f32) * cell;
        let edge = if columns * rows > 1 {
            0.5 / size
        } else {
            Vec2::ZERO
        };
        let (low, high) = (from + edge, from + cell - edge);
        let [left, top, right, bottom] = shown.source;
        let wide = Vec2::new(right - left, bottom - top);
        let (low, high) = (low * wide, high * wide);
        Some(Shown {
            page: shown.page,
            source: [left + low.x, top + low.y, left + high.x, top + high.y],
            size: [shown.size[0] / columns.max(1), shown.size[1] / rows.max(1)],
        })
    }

    fn sprite(
        &mut self,
        matrix: &Affine3A,
        sprite: &Sprite,
        (tint, figure, roundest): (Vec3, Figure, f32),
        time: f32,
    ) {
        let [red, green, blue] = tint.to_array();
        let mut color = [red, green, blue, sprite.opacity.clamp(0.0, 1.0)];
        let (mut kind, mut page) = (figure as u32 as f32, 0);
        let mut source = [0.0, 0.0, 1.0, 1.0];
        if !sprite.picture.is_empty() {
            let grid = [sprite.columns, sprite.rows];
            match self.cell(&sprite.picture, sprite.cell(time), grid) {
                Some(mut found) => {
                    if sprite.mirror {
                        found.source.swap(0, 2);
                    }
                    if sprite.border > 0.0 {
                        let quads = scenery::framed(matrix, sprite.border, &found, color);
                        self.pieces.extend(quads.into_iter().map(|quad| Piece {
                            layer: sprite.layer,
                            page: found.page,
                            foot: 0.0,
                            quad,
                        }));
                        return;
                    }
                    (kind, source, page) = (PICTURE, found.source, found.page);
                }
                None => (kind, color) = (PLAIN, MISSING),
            }
        }
        let mut corner = 0.0;
        if kind == Figure::Rounded as u32 as f32 && sprite.picture.is_empty() {
            let sides = [Vec3::X, Vec3::Y].map(|side| matrix.transform_vector3(side).length());
            let least = sides[0].min(sides[1]);
            corner = if sprite.corner > 0.0 {
                sprite.corner.min(least * 0.5)
            } else {
                (least * 0.25).min(roundest)
            };
            kind = ROUND;
        }
        let quad = quad(
            matrix,
            Vec2::ZERO,
            Vec2::splat(0.5),
            [kind, corner],
            source,
            color,
        );
        self.pieces.push(Piece {
            layer: sprite.layer,
            page,
            foot: 0.0,
            quad,
        });
    }

    fn tiles(&mut self, matrix: &Affine3A, tiles: &Tiles, time: f32, frame: &Frame) {
        let [red, green, blue] = tiles.color.to_array();
        let color = [red, green, blue, tiles.opacity.clamp(0.0, 1.0)];
        let grid = [tiles.columns.max(1), tiles.rows.max(1)];
        let [low, high] = seen_by(matrix, frame);
        for (middle, cell) in Tiles::cells_within(&tiles.map, low, high) {
            let cell = Tiles::shown(&tiles.moving, cell, time, tiles.speed) % (grid[0] * grid[1]);
            let place = [cell % grid[0], cell / grid[0]];
            let (kind, source, page) = match self.cell(&tiles.picture, place, grid) {
                Some(shown) => (PICTURE, shown.source, shown.page),
                None => (PLAIN, [0.0, 0.0, 1.0, 1.0], 0),
            };
            let half = Vec2::splat(0.5 + 1e-3);
            self.pieces.push(Piece {
                layer: tiles.layer,
                page,
                foot: 0.0,
                quad: quad(matrix, middle, half, [kind, 0.0], source, color),
            });
        }
    }

    fn words(
        &mut self,
        matrix: &Affine3A,
        text: &str,
        look: (f32, [f32; 4], Align, i32),
        pixel: f32,
    ) -> [Vec2; 2] {
        let (size, color, align, layer) = look;
        let scale = matrix.transform_vector3(Vec3::Y).length();
        let pixels = size * scale / pixel;
        let lines: Vec<_> = text.split('\n').collect();
        let mut low = Vec2::splat(f32::MAX);
        let mut high = Vec2::splat(f32::MIN);
        let top = (lines.len() as f32 - 1.0) * 0.5 * LINE * size;
        for (index, line) in lines.iter().enumerate() {
            let wide = self.letters.width(line) * size;
            let mut x = match align {
                Align::Left => 0.0,
                Align::Center => -wide * 0.5,
                Align::Right => -wide,
            };
            let y = top - index as f32 * LINE * size;
            low = low.min(Vec2::new(x, y - size * 0.5));
            high = high.max(Vec2::new(x + wide, y + size * 0.5));
            for letter in line.chars() {
                let Some(found) = self.letters.get(letter, pixels, self.gpu.as_ref()) else {
                    continue;
                };
                let [left, bottom, wide, high] = found.place.map(|side| side * size);
                let half = Vec2::new(wide, high) * 0.5;
                if wide * high > 0.0 {
                    let middle = Vec2::new(x + left, y - size * 0.35 + bottom) + half;
                    self.pieces.push(Piece {
                        layer,
                        page: 0,
                        foot: 0.0,
                        quad: quad(matrix, middle, half, [LETTER, 0.0], found.source, color),
                    });
                }
                x += found.advance * size;
            }
        }
        [low, high]
    }

    fn speech(&mut self, head: Vec3, words: &str, (frame, others): (&Frame, &[[Vec2; 2]])) -> [Vec2; 2] {
        let size = frame.half.y * 0.085;
        let pixel = frame.half.y;
        let wide = words
            .split('\n')
            .map(|line| self.letters.width(line))
            .fold(0.0, f32::max)
            * size;
        let high = words.split('\n').count() as f32 * LINE * size;
        let half = Vec2::new(wide * 0.5 + size * 0.7, high * 0.5 + size * 0.35);
        let room = (frame.half - half - size * 0.3).max(Vec2::ZERO);
        let middle = Vec2::new(head.x, head.y + half.y + size * 0.7);
        let middle = bubbles::place(middle, half, (frame.middle, room), others, size * 0.2);
        let matrix = Affine3A::from_translation(middle.extend(0.0));
        let paper = [1.0, 1.0, 1.0, 1.0];
        let tail = Affine3A::from_scale_rotation_translation(
            Vec3::new(size * 0.8, -size * 0.8, 1.0),
            thrust_core::math::Quat::IDENTITY,
            Vec3::new(
                head.x,
                (head.y + size * 0.45).max(middle.y - half.y - size * 0.25),
                0.0,
            ),
        );
        for quad in [
            quad(&tail, Vec2::ZERO, Vec2::splat(0.5), [2.0, 0.0], [0.0; 4], paper),
            quad(&matrix, Vec2::ZERO, half, [ROUND, size * 0.5], [0.0; 4], paper),
        ] {
            self.pieces.push(Piece {
                layer: TOP,
                page: 0,
                foot: 0.0,
                quad,
            });
        }
        let look = (size, [0.13, 0.14, 0.18, 1.0], Align::Center, TOP);
        self.words(&matrix, words, look, pixel * 2.0 / 720.0);
        [middle, half]
    }

    fn placed(&self, matrix: Affine3A, on_screen: bool, aside: f32, frame: &Frame) -> Affine3A {
        if !on_screen {
            return matrix;
        }
        let (middle, scale) = frame.glass;
        let mut own = matrix;
        own.translation.x += aside;
        Affine3A::from_translation(middle.extend(0.0)) * Affine3A::from_scale(Vec3::splat(scale)) * own
    }

    pub fn sync(
        &mut self,
        world: &mut World,
        places: &crate::eye::Known,
        frame: &Frame,
        size: [u32; 2],
    ) -> Result<bool> {
        self.collect();
        self.letters.renew();
        self.pieces.clear();
        self.items.clear();
        self.mood = self.shine(world, places, frame)?;
        let space = world.resource::<Space>();
        let (crisp, by_height) = space.map_or((false, false), |space| (space.crisp, space.by_height));
        self.pictures.set_crisp(crisp, self.gpu.as_ref())?;
        let time = world.resource::<Clock>().map_or(0.0, |clock| clock.time);
        let blink = self.begun.elapsed().as_secs_f32();
        let pixel = frame.half.y * 2.0 / size[1].max(1) as f32;
        let mut query = world.query::<(
            Entity,
            Option<&Sprite>,
            Option<&Text>,
            Option<&Tiles>,
            Option<&Speech>,
            Option<&Sparks>,
            Option<&Polygon>,
        ), ()>()?;
        let found = query.on(world)?;
        let found = found
            .iter()
            .filter(|(_, sprite, text, tiles, speech, sparks, polygon)| {
                let still = sprite.is_some() || text.is_some() || tiles.is_some() || polygon.is_some();
                still || speech.is_some() || sparks.is_some()
            });
        let entities = found.map(|(entity, ..)| entity).filter(|entity| {
            let mine = self.only.as_ref().is_none_or(|only| only.contains(entity));
            mine && !self.without.contains(entity)
        });
        let entities: Vec<_> = entities.collect();
        let clock = world.resource::<Clock>().map_or(0, |clock| clock.step);
        let mut menus = world.query::<(Entity, &Menu), ()>()?;
        let menus = menus.on(world)?;
        let mut closed: Vec<_> = menus
            .iter()
            .filter(|(_, menu)| !menu.open)
            .map(|(menu, _)| menu)
            .collect();
        let open = menus.iter().any(|(_, menu)| menu.open);
        let near = self.near.filter(|_| clock == 0);
        let seen = near.map_or_else(Vec::new, |near| {
            let mut path = crate::widgets::above(world, places, near);
            path.push(near);
            path
        });
        closed.retain(|menu| !seen.contains(menu));
        closed.extend(crate::gadgets::shut_pages(world, &seen)?);
        if clock > 0 {
            closed.extend(crate::thumbs::hidden(world, open)?);
        }
        let absent = crate::gadgets::patterns(world)?;
        closed.extend(absent.iter().copied());
        self.entries.begin(world)?;
        let mut entries = std::mem::take(&mut self.entries);
        if !frame.only_screen && self.only.is_none() {
            self.strands(world, places)?;
        }
        let laid = lists::laid(world, places, frame)?;
        let styled = lists::styled(world)?;
        let mut said = Vec::new();
        for entity in entities {
            if !closed.is_empty() {
                let path = crate::widgets::above(world, places, entity);
                let is_page = closed.contains(&entity) && world.get::<Menu>(entity).is_none();
                if is_page || path.iter().any(|parent| closed.contains(parent)) {
                    continue;
                }
            }
            let press = world.get::<Press>(entity).map_or(1.0, Press::size);
            let (matrix, is_laid, shrink) = match laid.get(&entity) {
                Some(Laid::Out) => continue,
                Some(Laid::At(own, shrink)) => (*own, true, *shrink),
                Some(Laid::Free) | None => (matrix_of(world, places, entity), false, 1.0),
            };
            let press = press * crate::thumbs::squeeze(world, entity);
            let push = crate::thumbs::pushed(world, places, entity);
            let matrix = Affine3A::from_translation(push) * matrix * Affine3A::from_scale(Vec3::splat(press));
            let aside = gadgets::aside(world, places, entity, (&matrix, is_laid), frame);
            let manner = entries.manner(world, places, entity, (blink, frame), |own| {
                let matrix = match laid.get(&own) {
                    Some(Laid::At(matrix, _)) => *matrix,
                    _ => matrix_of(world, places, own),
                };
                let sprite = world.get::<Sprite>(own).map(|own| own.on_screen);
                let fixed = sprite.or(world.get::<Text>(own).map(|own| own.on_screen));
                let is_laid = matches!(laid.get(&own), Some(Laid::At(..)));
                let aside = gadgets::aside(world, places, own, (&matrix, is_laid), frame);
                let matrix = self.placed(matrix, fixed.unwrap_or(true), aside, frame);
                matrix.translation.into()
            });
            let first = self.pieces.len();
            let known = self.items.len();
            let style = styled.then(|| lists::style(world, places, entity)).flatten();
            let mut top = matrix.translation.y;
            let mut from = self.pieces.len();
            let foot = if by_height {
                foot_of(world, places, entity)
            } else {
                0.0
            };
            if let Some(tiles) = world.get::<Tiles>(entity).filter(|_| !frame.only_screen) {
                if !tiles.hidden {
                    self.tiles(&matrix, tiles, time, frame);
                }
                let size = Tiles::size(&tiles.map);
                let (low, high) = (Vec2::new(0.0, -size.y), Vec2::new(size.x, 0.0));
                self.items.push(Item {
                    entity,
                    matrix,
                    low,
                    high,
                    layer: tiles.layer,
                    cells: Some(tiles.map.clone()),
                    corners: Vec::new(),
                });
            }
            if let Some(polygon) = world.get::<Polygon>(entity).filter(|_| !frame.only_screen) {
                self.polygon(&matrix, polygon);
                let [low, high] = polygon.bounds();
                self.items.push(Item {
                    entity,
                    matrix,
                    low,
                    high,
                    layer: polygon.layer,
                    cells: None,
                    corners: polygon.points.clone(),
                });
            }
            if let Some(sparks) = world.get::<Sparks>(entity).filter(|_| !frame.only_screen) {
                self.sparks(&matrix, sparks, time);
            }
            self.settle(from, foot, false);
            from = self.pieces.len();
            let sprite = world.get::<Sprite>(entity);
            let mut marked = 0.0;
            if let Some(sprite) =
                sprite.filter(|sprite| !sprite.hidden && (sprite.on_screen || !frame.only_screen))
            {
                let matrix = manner.moved(self.placed(matrix, sprite.on_screen, aside, frame));
                let bar = world.get::<Bar>(entity);
                let pressed = gadgets::is_button(world, entity);
                let dress = match style.filter(|_| sprite.on_screen && sprite.picture.is_empty()) {
                    Some(style) => style.dress(sprite.figure, pressed),
                    None => (sprite.color, sprite.figure),
                };
                let (tint, picture) = gadgets::felt(world, entity, dress.0, &sprite.picture);
                let dress = (tint, dress.1);
                let other = (picture != sprite.picture).then(|| Sprite {
                    picture,
                    ..sprite.clone()
                });
                let sprite = other.as_ref().unwrap_or(sprite);
                let roundest = if world.get::<Rows>(entity).is_some() {
                    LIST_CORNER * shrink * frame.glass.1
                } else {
                    f32::MAX
                };
                let dress = (dress.0, dress.1, roundest);
                match world.get::<Backdrop>(entity) {
                    Some(backdrop) => {
                        for copy in scenery::spread(&matrix, backdrop, frame, time) {
                            self.sprite(&copy, sprite, dress, time);
                        }
                    }
                    None => self.sprite(&matrix, sprite, dress, time),
                }
                if let Some(bar) = bar {
                    let color = style.map_or(bar.color, |style| style.button);
                    if matches!(bar.gauge, Gauge::Ring | Gauge::Pieces) {
                        self.gauge(&matrix, sprite, bar, color);
                    } else {
                        self.bar(&matrix, sprite, bar, color);
                    }
                }
                if let Some(toggle) = world.get::<Toggle>(entity) {
                    marked = self.tick(
                        &matrix,
                        toggle,
                        (sprite.layer, 1.0),
                        style.filter(|_| sprite.on_screen),
                    );
                }
                let up = matrix.matrix3.abs() * thrust_core::math::Vec3A::splat(0.5);
                top = matrix.translation.y + up.y;
                self.items.push(Item {
                    entity,
                    matrix,
                    low: Vec2::splat(-0.5),
                    high: Vec2::splat(0.5),
                    layer: sprite.layer,
                    cells: None,
                    corners: Vec::new(),
                });
                self.settle(from, foot, sprite.on_screen);
                from = self.pieces.len();
            }
            let text = world.get::<Text>(entity);
            if let Some(text) = text.filter(|text| !text.hidden && (text.on_screen || !frame.only_screen)) {
                let mut matrix = manner.moved(self.placed(matrix, text.on_screen, aside, frame));
                let whole = matrix;
                let room = matrix.matrix3.x_axis.length() * 0.5;
                if sprite.is_some() {
                    let size = Vec3::splat(press * shrink)
                        .to_array()
                        .map(|size| size * if text.on_screen { frame.glass.1 } else { 1.0 });
                    for (axis, size) in [&mut matrix.matrix3.x_axis, &mut matrix.matrix3.y_axis]
                        .into_iter()
                        .zip(size)
                    {
                        *axis = axis.normalize_or_zero() * size;
                    }
                }
                let style = style.filter(|_| text.on_screen);
                let color = style.map_or(text.color, |style| style.words);
                let letters = style.map_or(1.0, |style| style.letters);
                let [red, green, blue] = color.to_array();
                let look = (
                    (text.size * letters).max(0.01),
                    [red, green, blue, 1.0],
                    text.align,
                    text.layer,
                );
                let choice = world.get::<Choice>(entity);
                if let Some(choice) = choice.filter(|_| sprite.is_some()) {
                    self.arrows(&whole, choice, (text.layer, look.1));
                }
                let words = match (world.get::<Field>(entity), choice) {
                    (Some(field), _) => field.shown(&text.words, blink),
                    (None, Some(choice)) if text.words.is_empty() => spoken(world, choice.own()).into_owned(),
                    _ => spoken(world, &text.words).into_owned(),
                };
                let words = if text.line > 0.0 {
                    let size = look.0;
                    wrapped(&words, text.line, |line| self.letters.width(line) * size)
                } else {
                    words
                };
                let reveal = text.reveal.max(0.0) * manner.reveal;
                let words = if reveal < 1.0 {
                    let count = words.chars().count() as f32 * reveal;
                    words.chars().take(count.round() as usize).collect()
                } else {
                    words
                };
                if sprite.is_some() {
                    let across = matrix.matrix3.x_axis;
                    let room = room - look.0 * GAP * across.length();
                    let away = across.normalize_or_zero() * room.max(0.0);
                    matrix.translation += away * text.align.way();
                    if text.align == Align::Left {
                        matrix.translation += across.normalize_or_zero() * marked;
                    }
                }
                let [low, high] = self.words(&matrix, &words, look, pixel);
                self.settle(from, foot, text.on_screen);
                from = self.pieces.len();
                if sprite.is_none() {
                    self.items.push(Item {
                        entity,
                        matrix,
                        low,
                        high,
                        layer: text.layer,
                        cells: None,
                        corners: Vec::new(),
                    });
                }
            }
            if manner.clear < 1.0 || manner.lift != 0 {
                for piece in &mut self.pieces[first..] {
                    piece.quad.color[3] *= manner.clear;
                    piece.layer = piece.layer.saturating_add(manner.lift);
                }
            }
            if manner.held {
                self.items.truncate(known);
            }
            if let Some(tip) = world.get::<Tip>(entity).filter(|tip| tip.is_seen()) {
                let on_screen = sprite.map(|own| own.on_screen).or(text.map(|own| own.on_screen));
                let matrix = self.placed(matrix, on_screen == Some(true), aside, frame);
                let up = matrix.matrix3.abs() * thrust_core::math::Vec3A::splat(0.5);
                let head = Vec3::new(matrix.translation.x, matrix.translation.y + up.y, 0.0);
                let from = self.pieces.len();
                said.push(self.speech(head, &spoken(world, &tip.words), (frame, &said)));
                self.settle(from, foot, true);
            }
            let speech = world.get::<Speech>(entity).filter(|_| !frame.only_screen);
            if let Some(speech) = speech.filter(|speech| speech.until > time && !speech.text.is_empty()) {
                let head = Vec3::new(matrix.translation.x, top, 0.0);
                said.push(self.speech(head, &spoken(world, &speech.text), (frame, &said)));
                self.settle(from, foot, true);
            }
        }
        self.entries = entries;
        self.sort(by_height);
        if self.only.is_none() {
            self.talk(world, time, frame, pixel);
        }
        Ok(!self.pieces.is_empty())
    }

    pub fn draw(&mut self, frame: &Frame, size: [u32; 2], back: Option<Vec3>) -> Result<()> {
        self.quads.clear();
        self.quads.extend(self.pieces.iter().map(|piece| piece.quad));
        let mut runs: Vec<(u32, usize)> = Vec::new();
        for (index, piece) in self.pieces.iter().enumerate() {
            match runs.last_mut() {
                Some((page, end)) if piece.page == 0 || *page == 0 || *page == piece.page => {
                    *page = (*page).max(piece.page);
                    *end = index + 1;
                }
                _ => runs.push((piece.page, index + 1)),
            }
        }
        let textures = self.pictures.textures();
        self.runs = runs.len();
        let runs: Vec<_> = runs
            .into_iter()
            .map(|(page, end)| (textures.get(&page).copied(), end))
            .collect();
        let view = [frame.middle.x, frame.middle.y, frame.half.x, frame.half.y];
        held(&mut self.gpu)?.draw(
            size,
            back.map(|back| back.to_array()),
            view,
            &self.mood,
            &self.quads,
            &runs,
        )
    }

    pub fn strokes(&self, frame: &Frame, size: [u32; 2], back: Option<Vec3>) -> Vec<Stroke> {
        let crisp = |page| self.pictures.is_crisp(page);
        strokes::strokes(&self.pieces, (frame, size), &self.mood, back, crisp)
    }

    pub fn pixels(&self) -> std::collections::HashMap<u32, std::sync::Arc<Pixels>> {
        self.pictures.pixels()
    }

    #[cfg(any(feature = "live", all(test, feature = "rays")))]
    pub fn read(&mut self, size: [u32; 2]) -> Result<Vec<u8>> {
        held(&mut self.gpu)?.read(size)
    }

    #[cfg(feature = "live")]
    pub fn post_box(&mut self) -> Result<&mut Gpu> {
        held(&mut self.gpu)
    }

    #[cfg(feature = "live")]
    pub fn counts(&self) -> [usize; 2] {
        [self.runs, self.quads.len()]
    }

    pub fn veil(&mut self, canvas: &Canvas, size: [u32; 2]) -> Result<()> {
        let rgba: Vec<u8> = canvas
            .pixels()
            .iter()
            .flat_map(|pixel| pixel.to_le_bytes())
            .collect();
        let gpu = held(&mut self.gpu)?;
        let picture = gpu.picture(canvas.size, &rgba, true, false)?;
        let [wide, high] = canvas.size.map(|side| side as f32 * 0.5);
        let quad = Quad {
            axes: [wide, 0.0, 0.0, high],
            place: [0.0, 0.0, PICTURE, 0.0],
            source: [0.0, 0.0, 1.0, 1.0],
            color: [1.0; 4],
        };
        let mood = Mood {
            light: 1.0,
            places: Vec::new(),
            colors: Vec::new(),
            shade: Vec::new(),
        };
        let view = [0.0, 0.0, size[0].max(1) as f32 * 0.5, size[1].max(1) as f32 * 0.5];
        let runs = [(Some(&picture), 1)];
        let drawn = gpu.draw(size, Some([0.0; 3]), view, &mood, &[quad], &runs);
        gpu.forget(&picture);
        drawn
    }

    pub fn present(&mut self, size: [u32; 2]) -> Result<()> {
        held(&mut self.gpu)?.present(size)
    }

    pub fn pick(&self, from: Vec3, way: Vec3, fits: impl Fn(Entity) -> bool) -> Option<(Entity, Vec3)> {
        if way.z.abs() < 1e-5 {
            return None;
        }
        let point = from - way * (from.z / way.z);
        pick(&self.items, point, fits).map(|entity| (entity, point))
    }

    pub fn spots(&self, point: Vec2) -> impl Iterator<Item = Widget> + '_ {
        spots(&self.items, point)
    }

    pub fn hand_over(&mut self) -> Vec<Item> {
        std::mem::take(&mut self.items)
    }

    #[cfg(feature = "live")]
    pub fn outline(&self, entity: Entity) -> Option<crate::picture::Outline> {
        let item = self.items.iter().find(|item| item.entity == entity)?;
        Some(crate::picture::Outline {
            matrix: item.matrix,
            low: item.low.extend(0.0),
            high: item.high.extend(0.0),
        })
    }
}

pub fn pick(items: &[Item], point: Vec3, fits: impl Fn(Entity) -> bool) -> Option<Entity> {
    let holds = |item: &&Item| {
        let own = item.matrix.inverse().transform_point3(point).truncate();
        let inside = own.cmpge(item.low).all() && own.cmple(item.high).all();
        let solid = |map: &String| Tiles::holds(map, own);
        let whole = item.corners.is_empty() || inside_of(&item.corners, own);
        inside && whole && fits(item.entity) && item.cells.as_ref().is_none_or(solid)
    };
    let mut best: Option<&Item> = None;
    for item in items.iter().filter(holds) {
        if best.is_none_or(|best| item.layer >= best.layer) {
            best = Some(item);
        }
    }
    best.map(|item| item.entity)
}

pub fn spots(items: &[Item], point: Vec2) -> impl Iterator<Item = Widget> + '_ {
    items.iter().map(move |item| {
        let own = item.matrix.inverse().transform_point3(point.extend(0.0));
        Widget {
            entity: item.entity,
            at: item.matrix.translation.truncate(),
            share: own.x + 0.5,
            rise: own.y + 0.5,
        }
    })
}

fn seen_by(matrix: &Affine3A, frame: &Frame) -> [Vec2; 2] {
    let back = matrix.inverse();
    let corners = [[-1.0, -1.0], [1.0, -1.0], [-1.0, 1.0], [1.0, 1.0]].map(|corner| {
        let corner = frame.middle + frame.half * Vec2::from(corner);
        back.transform_point3(corner.extend(0.0)).truncate()
    });
    let low = corners.into_iter().fold(Vec2::INFINITY, Vec2::min);
    let high = corners.into_iter().fold(Vec2::NEG_INFINITY, Vec2::max);
    if low.is_finite() && high.is_finite() {
        [low - 1.0, high + 1.0]
    } else {
        [Vec2::splat(-1e6), Vec2::splat(1e6)]
    }
}

fn foot_of(world: &World, places: &crate::eye::Known, entity: Entity) -> f32 {
    let path = crate::widgets::above(world, places, entity);
    let root = path.last().copied().unwrap_or(entity);
    let matrix = matrix_of(world, places, root);
    let up = if world.get::<Sprite>(root).is_some() {
        matrix.matrix3.x_axis.y.abs() + matrix.matrix3.y_axis.y.abs()
    } else {
        0.0
    };
    matrix.translation.y - up * 0.5
}

pub fn eye(world: &mut World) -> Result<Option<Eye>> {
    let Some((eye, height)) = camera_height(world)? else {
        return Ok(None);
    };
    let away = height.max(0.1) * 0.5 / (eye.angle * 0.5).tan();
    Ok(Some(Eye {
        from: eye.from.with_z(away),
        forward: Vec3::NEG_Z,
        angle: eye.angle,
        lean: None,
    }))
}

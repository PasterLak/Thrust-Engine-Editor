use super::Show;
use crate::eye::{matrix_of, through};
use crate::loader::Wanted;
use std::collections::{HashMap, HashSet};
use thrust_core::Result;
use thrust_core::math::Vec3;
use thrust_ecs::{Entity, World};
use thrust_gl::{Board, Film};
use thrust_play::{Camera, Screen, Thing, is_exactly};
use thrust_scene::Canvas;
use thrust_video::{Movie, MovieDesc, Reel};

const MOST: usize = 32;
const THREADS: usize = 2;
const WIDE: [u32; 2] = [16, 9];
const DARK: [u8; 4] = [14, 15, 18, 255];

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Key {
    Kept(u32),
    Born(Entity),
}

struct Playing {
    movie: Movie,
    canvas: Canvas,
}

struct Shown {
    slot: usize,
    file: String,
    again: bool,
    playing: Option<Playing>,
    film: Option<Film>,
    board: Option<Board>,
    dark: bool,
    failed: Option<Asked>,
    seen: u64,
}

type Asked = (String, String, u32);

fn asked(screen: &Screen) -> Asked {
    (screen.file.clone(), screen.watches.clone(), screen.detail)
}

fn is_same(asked: &Asked, screen: &Screen) -> bool {
    asked.0 == screen.file && asked.1 == screen.watches && asked.2 == screen.detail
}

#[derive(Default)]
pub struct Screens {
    shown: HashMap<Key, Shown>,
    reels: HashMap<String, Option<Reel>>,
    round: u64,
    unsettled: usize,
    lent: HashSet<usize>,
    edition: u32,
}

fn begin(reel: &Reel, again: bool) -> Result<Playing> {
    let desc = MovieDesc {
        threads: THREADS,
        looped: again,
    };
    Ok(Playing {
        canvas: Canvas::blank(reel.size()),
        movie: Movie::new(reel.clone(), &desc)?,
    })
}

fn key_of(world: &World, places: &crate::eye::Known, entity: Entity) -> Key {
    let id = world.get::<Thing>(entity).map_or(0, |thing| thing.id);
    if places.get(&id) == Some(&entity) {
        Key::Kept(id)
    } else {
        Key::Born(entity)
    }
}

fn camera_named(world: &mut World, wanted: &str) -> Result<Option<Entity>> {
    let mut query = world.query::<(Entity, &Camera), ()>()?;
    let cameras: Vec<_> = query.on(world)?.iter().map(|(entity, _)| entity).collect();
    Ok(cameras
        .into_iter()
        .find(|entity| is_exactly(world, *entity, wanted)))
}

impl Screens {
    #[cfg(feature = "live")]
    pub fn forget(&mut self) {
        self.shown.clear();
        self.lent.clear();
        self.edition += 1;
    }

    pub fn edition(&self) -> u32 {
        self.edition
    }

    #[cfg(feature = "live")]
    pub fn is_unsettled(&self) -> bool {
        self.unsettled > 0
    }

    pub fn take(&mut self, file: &str, reel: Option<Reel>) {
        self.reels.insert(file.to_owned(), reel);
        for shown in self.shown.values_mut().filter(|shown| shown.file == file) {
            (shown.playing, shown.dark) = (None, false);
        }
    }

    fn free_slot(&self) -> Option<usize> {
        let free = |slot: &usize| self.shown.values().all(|shown| shown.slot != *slot);
        (0..MOST).find(|slot| free(slot) && !self.lent.contains(slot))
    }
}

impl Show {
    pub fn lend_board(&mut self) -> Option<usize> {
        let slot = self.screens.free_slot()?;
        self.screens.lent.insert(slot);
        Some(slot)
    }

    pub fn paint_board(&mut self, slot: usize, canvas: &Canvas) -> Result<()> {
        self.screens.unsettled = MOST;
        self.renderer.paint_board(slot, canvas)
    }

    pub fn lay_board(&mut self, slot: usize, board: Board) -> Result<()> {
        self.screens.unsettled = MOST;
        self.renderer.place_board(slot, Some(board))
    }

    pub fn lift_board(&mut self, slot: usize) -> Result<()> {
        self.screens.lent.remove(&slot);
        self.renderer.place_board(slot, None)
    }

    pub(super) fn lay_screens(&mut self, world: &mut World, places: &crate::eye::Known) -> Result<()> {
        self.screens.round += 1;
        self.screens.unsettled = self.screens.unsettled.saturating_sub(1);
        let mut query = world.query::<(Entity, &Screen), ()>()?;
        let entities: Vec<_> = query.on(world)?.iter().map(|(entity, _)| entity).collect();
        for entity in entities {
            let key = key_of(world, places, entity);
            if let Err(error) = self.lay_screen(world, places, (key, entity)) {
                let failed = world.get::<Screen>(entity).map(asked);
                if let Some(shown) = self.screens.shown.get_mut(&key) {
                    (shown.failed, shown.playing, shown.film, shown.board) = (failed, None, None, None);
                    (shown.seen, shown.dark) = (self.screens.round, false);
                    shown.file.clear();
                    self.renderer.place_board(shown.slot, None)?;
                }
                self.problems.push(error.message);
            }
        }
        let round = self.screens.round;
        let gone = |shown: &Shown| shown.seen != round;
        for (_, shown) in self.screens.shown.extract_if(|_, shown| gone(shown)) {
            self.renderer.place_board(shown.slot, None)?;
        }
        Ok(())
    }

    fn lay_screen(
        &mut self,
        world: &mut World,
        places: &crate::eye::Known,
        (key, entity): (Key, Entity),
    ) -> Result<()> {
        let round = self.screens.round;
        if !self.screens.shown.contains_key(&key) {
            let Some(slot) = self.screens.free_slot() else {
                return Ok(());
            };
            let fresh = Shown {
                slot,
                file: String::new(),
                again: true,
                playing: None,
                film: None,
                board: None,
                dark: false,
                failed: None,
                seen: round,
            };
            self.screens.shown.insert(key, fresh);
        }
        if let Some(shown) = self.screens.shown.get_mut(&key)
            && let Some(failed) = &shown.failed
        {
            shown.seen = round;
            if world
                .get::<Screen>(entity)
                .is_some_and(|screen| is_same(failed, screen))
            {
                return Ok(());
            }
            shown.failed = None;
        }
        let film = self.film_of(world, places, entity)?;
        let Some(screen) = world.get::<Screen>(entity) else {
            return Ok(());
        };
        let Some(shown) = self.screens.shown.get_mut(&key) else {
            return Ok(());
        };
        shown.seen = round;
        let mut size = WIDE;
        if let Some(film) = film {
            if shown.film != Some(film)
                && let Some(painter) = self.renderer.simple()
            {
                painter.film_board(shown.slot, Some(&film))?;
                (shown.film, shown.playing, shown.dark) = (Some(film), None, false);
                shown.file.clear();
                self.screens.unsettled = MOST;
            }
        } else {
            if shown.file != screen.file || shown.again != screen.again {
                screen.file.clone_into(&mut shown.file);
                (shown.again, shown.playing, shown.dark) = (screen.again, None, false);
                if !screen.file.is_empty() && !self.screens.reels.contains_key(&screen.file) {
                    self.loader.ask(Wanted::Film(screen.file.clone()));
                }
            }
            let reel = self.screens.reels.get(&shown.file).and_then(Option::as_ref);
            if let Some(reel) = reel {
                if shown.playing.is_none() {
                    shown.playing = Some(begin(reel, screen.again)?);
                }
                size = reel.size();
            }
            #[cfg(feature = "live")]
            let waits = !self.skies.is_acting();
            #[cfg(not(feature = "live"))]
            let waits = false;
            let mut shows = false;
            if let Some(playing) = &mut shown.playing {
                let at = f64::from(screen.at.max(0.0));
                let turned = if waits {
                    playing.movie.wait(at)
                } else {
                    playing.movie.show(at)
                };
                match turned {
                    Ok(fresh) => {
                        if let Some(pixels) = playing.movie.pixels().filter(|_| fresh) {
                            playing.canvas.copy(pixels, size, [0, 0]);
                            self.renderer.paint_board(shown.slot, &playing.canvas)?;
                        }
                        shows = playing.movie.pixels().is_some();
                    }
                    Err(error) => {
                        self.problems.push(format!("{}: {}", shown.file, error.message));
                        self.screens.reels.insert(shown.file.clone(), None);
                        shown.playing = None;
                    }
                }
            }
            if shows {
                shown.dark = false;
            } else if !shown.dark || shown.film.is_some() {
                let mut canvas = Canvas::blank(WIDE);
                canvas.clear(DARK);
                self.renderer.paint_board(shown.slot, &canvas)?;
                shown.dark = true;
            }
            shown.film = None;
        }
        let width = screen.span.max(0.01);
        let board = Board {
            transform: matrix_of(world, places, entity),
            size: [width, width * size[1] as f32 / size[0] as f32],
            opacity: screen.opacity.clamp(0.0, 1.0),
        };
        if shown.board != Some(board) {
            self.renderer.place_board(shown.slot, Some(board))?;
            shown.board = Some(board);
            self.screens.unsettled = MOST;
        }
        Ok(())
    }

    fn film_of(
        &mut self,
        world: &mut World,
        places: &crate::eye::Known,
        entity: Entity,
    ) -> Result<Option<Film>> {
        let Some(screen) = world
            .get::<Screen>(entity)
            .filter(|screen| !screen.watches.is_empty())
        else {
            return Ok(None);
        };
        let (wanted, rows) = (screen.watches.clone(), screen.detail.clamp(36, 1152));
        if self.renderer.simple().is_none() {
            return Ok(None);
        }
        let Some(camera) = camera_named(world, &wanted)? else {
            return Ok(None);
        };
        let matrix = matrix_of(world, places, camera);
        let angle = world.get::<Camera>(camera).map_or(60.0, |camera| camera.angle);
        let eye = through(matrix, angle);
        Ok(Some(Film {
            eye: eye.from,
            forward: eye.forward,
            up: Vec3::from(matrix.matrix3.y_axis).normalize_or(Vec3::Y),
            vertical_fov: eye.angle,
            size: [(rows * WIDE[0]).div_ceil(WIDE[1]), rows],
        }))
    }
}

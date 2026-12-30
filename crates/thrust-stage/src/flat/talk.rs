use super::{Align, Flat, Frame, LINE, Piece, ROUND, TOP, quad};
use crate::language::spoken;
use thrust_core::math::{Affine3A, Quat, Vec2, Vec3};
use thrust_ecs::World;
use thrust_play::SCREEN;
use thrust_play::blocks::TalkState;

const SIZE: f32 = 0.36;
const NAME: f32 = 0.3;
const TRIANGLE: f32 = 2.0;
const PAPER: [f32; 4] = [0.055, 0.06, 0.085, 0.94];
const CHOSEN: [f32; 4] = [1.0, 0.55, 0.25, 0.3];
const INK: [f32; 4] = [0.95, 0.95, 0.97, 1.0];
const PALE: [f32; 4] = [0.74, 0.76, 0.82, 1.0];
const WARM: [f32; 4] = [1.0, 0.72, 0.36, 1.0];

impl Flat {
    fn broken(&self, words: &str, wide: f32) -> Vec<String> {
        let mut lines = Vec::new();
        for line in words.split('\n') {
            let mut now = String::new();
            for word in line.split(' ') {
                let longer = if now.is_empty() {
                    word.to_owned()
                } else {
                    format!("{now} {word}")
                };
                if self.letters.width(&longer) * SIZE > wide && !now.is_empty() {
                    lines.push(std::mem::replace(&mut now, word.to_owned()));
                } else {
                    now = longer;
                }
            }
            lines.push(now);
        }
        lines
    }

    fn talk_box(&mut self, base: &Affine3A, middle: Vec2, half: Vec2, kind: [f32; 2], color: [f32; 4]) {
        let matrix = *base * Affine3A::from_translation(middle.extend(0.0));
        self.pieces.push(Piece {
            layer: TOP,
            page: 0,
            foot: 0.0,
            quad: quad(&matrix, Vec2::ZERO, half, kind, [0.0; 4], color),
        });
    }

    fn talk_line(&mut self, base: &Affine3A, at: Vec2, words: &str, size: f32, color: [f32; 4], pixel: f32) {
        let matrix = *base * Affine3A::from_translation(at.extend(0.0));
        self.words(&matrix, words, (size, color, Align::Left, TOP), pixel);
    }

    pub(super) fn talk(&mut self, world: &World, time: f32, frame: &Frame, pixel: f32) {
        let Some(talk) = world.resource::<TalkState>().filter(|talk| talk.is_on(time)) else {
            return;
        };
        let from = self.pieces.len();
        let scale = frame.half.y / (SCREEN * 0.5);
        let base = Affine3A::from_scale_rotation_translation(
            Vec3::splat(scale),
            Quat::IDENTITY,
            frame.middle.extend(0.0),
        );
        let (wide, inner) = (TalkState::wide(frame.half / scale), TalkState::inner());
        let room = wide - inner * 2.0;
        let lines = if talk.words.is_empty() {
            Vec::new()
        } else {
            self.broken(&spoken(world, &talk.words), room)
        };
        let count = talk.choices.len();
        let floor = TalkState::floor();
        let foot = if count > 0 {
            talk.row(0) + TalkState::row_height() * 0.5 + 0.1
        } else {
            floor + inner
        };
        let text = lines.len() as f32 * LINE * SIZE;
        let name = if talk.who.is_empty() || lines.is_empty() {
            0.0
        } else {
            NAME * 1.6
        };
        let top = foot + text + name + inner * if lines.is_empty() { 0.4 } else { 0.8 };
        let half = Vec2::new(wide, top - floor) * 0.5;
        let left = inner - half.x;
        self.talk_box(&base, Vec2::new(0.0, floor + half.y), half, [ROUND, 0.22], PAPER);
        if name > 0.0 {
            let at = Vec2::new(left, foot + text + name * 0.5);
            self.talk_line(&base, at, &spoken(world, &talk.who), NAME, WARM, pixel);
        }
        let mut letters = talk.letters(time);
        if letters >= talk.words.chars().count() {
            letters = usize::MAX;
        }
        for (place, line) in lines.iter().enumerate() {
            let shown: String = line.chars().take(letters).collect();
            letters = letters.saturating_sub(line.chars().count() + 1);
            let y = foot + text - (place as f32 + 0.5) * LINE * SIZE;
            self.talk_line(&base, Vec2::new(left, y), &shown, SIZE, INK, pixel);
        }
        for (place, words) in talk.choices.iter().enumerate() {
            let middle = Vec2::new(0.0, talk.row(place));
            let chosen = place == talk.chosen as usize;
            if chosen {
                let half = Vec2::new(half.x - inner * 0.5, TalkState::row_height() * 0.46);
                self.talk_box(&base, middle, half, [ROUND, 0.12], CHOSEN);
            }
            let words = format!("{}.  {}", place + 1, spoken(world, words));
            let size = SIZE * (room / (self.letters.width(&words) * SIZE).max(1e-6)).min(1.0);
            let color = if chosen { INK } else { PALE };
            self.talk_line(&base, Vec2::new(left, middle.y), &words, size, color, pixel);
        }
        if count == 0 && talk.open && letters > 0 {
            let hop = (time * 5.0).sin() * 0.04;
            let middle = Vec2::new(half.x - inner, floor + inner * 0.75 + hop);
            self.talk_box(&base, middle, Vec2::new(0.11, -0.08), [TRIANGLE, 0.0], WARM);
        }
        self.settle(from, 0.0, true);
    }
}

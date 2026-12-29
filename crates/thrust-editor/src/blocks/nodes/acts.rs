use super::super::ask::{Answer, Ask, Deed, Want};
use super::super::canvas::Canvas;
use super::super::tree::{self, Spot};
use super::super::{Bench, Known, View, shelf};
use super::links::{self, Pin, Seated};
use super::{Graph, HEAD, map, row};
use thrust_play_build::blocks::{Fill, Kind, Note, Program, Stack};
use thrust_ui::{Stroke, Typed, Ui};

impl Bench {
    pub(super) fn fold(&mut self, program: &mut Program, picked: &[Seated]) -> bool {
        let open =
            |block: &thrust_play_build::blocks::Block| !block.slots.is_empty() || !block.arms.is_empty();
        let mut any = false;
        links::each(program, |_, block| {
            let own = block.seat.at.is_some_and(|at| picked.contains(&at));
            any |= own && open(block) && !block.seat.folded;
        });
        links::each_mut(program, |block| {
            if open(block) && block.seat.at.is_some_and(|at| picked.contains(&at)) {
                block.seat.folded = any;
            }
        });
        !picked.is_empty()
    }

    fn line_up(&mut self, program: &mut Program, down: bool) -> bool {
        let axis = usize::from(!down);
        let Some(first) = self
            .net
            .picked
            .iter()
            .copied()
            .min_by(|one, two| one[1 - axis].total_cmp(&two[1 - axis]))
        else {
            return false;
        };
        let mut moved = Vec::new();
        for at in std::mem::take(&mut self.net.picked) {
            let mut by = [0.0; 2];
            by[axis] = first[axis] - at[axis];
            moved.extend(links::shift(program, &[at], by));
        }
        self.net.picked = moved;
        self.net.picked.len() > 1
    }

    fn keep_copy(&mut self, program: &Program) {
        let stacks = links::copy(program, &self.net.picked);
        if let Some(first) = stacks.first() {
            self.copied.clone_from(&first.blocks);
            links::strip(&mut self.copied);
            self.net.copied = stacks;
        }
    }

    fn cut_all(&mut self, program: &mut Program) -> bool {
        let mut changed = false;
        for at in self.net.picked.clone() {
            let Some(card) = links::get(program, at) else {
                continue;
            };
            let slots = (0..card.slots.len()).map(|slot| Pin::Slot(at, slot));
            let arms = (0..card.arms.len()).map(|arm| Pin::Arm(at, arm));
            let pins: Vec<_> = slots
                .chain(arms)
                .chain([Pin::Into(at), Pin::Next(at), Pin::Value(at)])
                .collect();
            for pin in pins {
                changed |= links::unlink(program, pin);
            }
        }
        changed
    }

    pub(super) fn node_deed(&mut self, ui: &mut Ui, program: &mut Program, deed: Deed, at: [f32; 2]) -> bool {
        let picked = self.net.picked.clone();
        match deed {
            Deed::Copy => {
                self.keep_copy(program);
                false
            }
            Deed::Cut => {
                self.keep_copy(program);
                self.node_deed(ui, program, Deed::Delete, at)
            }
            Deed::Duplicate => {
                let stacks = links::copy(program, &picked);
                self.net.picked = links::paste(program, &stacks, None);
                !self.net.picked.is_empty()
            }
            Deed::Paste => {
                let copied = self.net.copied.clone();
                self.net.picked = links::paste(program, &copied, Some(at));
                !copied.is_empty()
            }
            Deed::Delete => {
                self.net.picked.clear();
                links::remove(program, &picked)
            }
            Deed::Fold => self.fold(program, &picked),
            Deed::Linked => {
                let found = picked.iter().flat_map(|at| links::family(program, *at));
                let mut found: Vec<_> = found.collect();
                found.dedup();
                self.net.picked = found;
                false
            }
            Deed::All => {
                self.net.picked.clear();
                links::each(program, |_, block| self.net.picked.extend(block.seat.at));
                false
            }
            Deed::Row => self.line_up(program, false),
            Deed::Column => self.line_up(program, true),
            Deed::Unlink => self.cut_all(program),
            Deed::Arrange => {
                self.net.arranging = true;
                false
            }
            Deed::Home => {
                self.homing = true;
                false
            }
            Deed::Note => {
                let paint = program.notes.len() as u8 % map::PAINTS.len() as u8;
                let mut canvas = Canvas::new(ui, [0.0; 2], 1.0, self.language).knowing(program);
                let graph = Graph::of(&mut canvas, program);
                let note = map::around(&graph, &picked, paint).unwrap_or(Note {
                    place: [at[0], at[1], 320.0, 200.0],
                    text: String::new(),
                    paint,
                });
                program.notes.push(note);
                let place = ui.pointer.at;
                self.ask = Some(Ask::words(place, Want::Note(program.notes.len() - 1), ""));
                true
            }
            Deed::Usual(_) | Deed::Save | Deed::Source => {
                let own = picked.first().and_then(|at| links::find(program, *at));
                own.is_some_and(|own| self.deed(program, &own, deed))
            }
            Deed::Value(slot) => {
                if let Some(node) = picked.first() {
                    let pin = Pin::Slot(*node, slot);
                    let place = [node[0] - 60.0, node[1] + row(slot)];
                    self.ask = Some(Ask::wired(ui.pointer.at, (pin, place), program, self.language));
                }
                false
            }
            Deed::Find => {
                self.ask = Some(Ask::finder(ui.pointer.at, Spot::Free(at), self.language));
                false
            }
            _ => false,
        }
    }

    fn add_node(
        &mut self,
        ui: &mut Ui,
        program: &mut Program,
        (known, kind): (&Known, &'static Kind),
        place: [f32; 2],
        pin: Option<Pin>,
    ) -> Option<Seated> {
        let mut block = shelf::fresh(kind, program, known);
        shelf::ensure_variable(program, &mut block);
        let [wide, _] = Canvas::new(ui, [0.0; 2], 1.0, self.language)
            .knowing(program)
            .own_size(&block);
        let mut slots = block.kinds().enumerate();
        let kind = pin
            .and_then(|pin| links::get(program, pin.seat()))
            .and_then(tree::value_kind);
        let open = |index: usize| matches!(block.slots[index], Fill::Plain(_));
        let slot = slots
            .clone()
            .find(|(index, slot)| slot.takes_blocks() && Some(slot.wants()) == kind && open(*index))
            .or_else(|| slots.find(|(_, slot)| slot.takes_blocks()))
            .map(|(index, _)| index);
        let [x, y] = place;
        let corner = match pin {
            Some(Pin::Into(_) | Pin::Slot(..)) => [x - wide, y - HEAD * 0.5],
            Some(Pin::Value(_)) => [x, y - row(slot.unwrap_or(0))],
            _ => [x, y - HEAD * 0.5],
        };
        block.seat.at = Some(corner.map(f32::round));
        let mut blocks = vec![block];
        links::apart(program, &mut blocks);
        let seat = blocks[0].seat.at?;
        program.stacks.push(Stack { at: seat, blocks });
        self.net.picked = vec![seat];
        let other = match pin? {
            Pin::Into(_) => Pin::Next(seat),
            Pin::Next(_) | Pin::Arm(..) => Pin::Into(seat),
            Pin::Slot(..) => Pin::Value(seat),
            Pin::Value(_) => Pin::Slot(seat, slot?),
        };
        let _ = links::link(program, pin?, other);
        Some(seat)
    }

    pub fn follow_nodes(
        &mut self,
        ui: &mut Ui,
        program: &mut Program,
        known: &Known,
        (place, want, answer): ([f32; 2], Want, Answer),
    ) -> bool {
        match (want, answer) {
            (Want::Add(Spot::Free(at)), Answer::Add(kind)) => {
                self.add_node(ui, program, (known, kind), at, None);
                true
            }
            (Want::Wire(pin, at), Answer::Add(kind)) => {
                self.add_node(ui, program, (known, kind), at, Some(pin));
                true
            }
            (Want::Between(into, at), Answer::Add(kind)) => {
                if let Some(seat) = self.add_node(ui, program, (known, kind), at, None) {
                    self.net.room = links::insert(program, into, seat);
                }
                true
            }
            (Want::Strand(pin, at), Answer::Deed(deed)) => match deed {
                Deed::Between => {
                    self.ask = Some(Ask::between(place, pin.seat(), at, self.language));
                    false
                }
                Deed::Straight => {
                    let child = super::net::pin_child(program, pin);
                    let block = links::get_mut(program, child);
                    block.is_some_and(|block| !std::mem::take(&mut block.seat.bends).is_empty())
                }
                _ => links::unlink(program, pin),
            },
            (Want::Bend(node, index), Answer::Deed(_)) => {
                let bends = links::get_mut(program, node).map(|block| &mut block.seat.bends);
                bends.is_some_and(|bends| {
                    let known = index < bends.len();
                    known.then(|| bends.remove(index)).is_some()
                })
            }
            (Want::Note(index), answer) if index < program.notes.len() => match answer {
                Answer::Fill(text) => {
                    let own = &mut program.notes[index].text;
                    let changed = *own != text;
                    *own = text;
                    changed
                }
                Answer::Deed(Deed::Rename) => {
                    let text = program.notes[index].text.clone();
                    self.ask = Some(Ask::words(place, Want::Note(index), &text));
                    false
                }
                Answer::Deed(Deed::Paint) => {
                    let note = &mut program.notes[index];
                    note.paint = (note.paint + 1) % map::PAINTS.len() as u8;
                    true
                }
                _ => {
                    program.notes.remove(index);
                    true
                }
            },
            (Want::Nodes(at) | Want::Ground(at), Answer::Deed(deed)) => self.node_deed(ui, program, deed, at),
            (want, answer) => self.follow(program, known, place, (want, answer)),
        }
    }

    pub fn node_keys(&mut self, ui: &mut Ui, program: &mut Program, view: &View) -> (bool, Option<bool>) {
        let (mut changed, mut travel) = (false, None);
        let own = view.inside(ui.pointer.at);
        for stroke in std::mem::take(&mut ui.pointer.typed) {
            let Stroke { typed, modifiers } = stroke;
            let deed = match typed {
                Typed::Shortcut('z') => {
                    travel = Some(!modifiers.shift);
                    continue;
                }
                Typed::Shortcut('y') => {
                    travel = Some(false);
                    continue;
                }
                Typed::Escape => {
                    self.net.picked.clear();
                    self.net.hold = super::net::Hold::None;
                    self.drag = None;
                    continue;
                }
                Typed::Delete | Typed::Backspace => Deed::Delete,
                Typed::Shortcut('d') => Deed::Duplicate,
                Typed::Shortcut('c') => Deed::Copy,
                Typed::Shortcut('x') => Deed::Cut,
                Typed::Shortcut('v') => Deed::Paste,
                Typed::Shortcut('a') => Deed::All,
                Typed::Text(letter) => match letter.to_ascii_lowercase() {
                    'a' | ' ' => Deed::Find,
                    'c' => Deed::Note,
                    'h' => Deed::Fold,
                    'l' => Deed::Linked,
                    'q' => Deed::Row,
                    'f' => Deed::Home,
                    _ => {
                        ui.pointer.typed.push(stroke);
                        continue;
                    }
                },
                _ => {
                    ui.pointer.typed.push(stroke);
                    continue;
                }
            };
            changed |= self.node_deed(ui, program, deed, own);
        }
        (changed, travel)
    }
}

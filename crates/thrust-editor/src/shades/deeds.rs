use super::finder::{Answer, Deed, Finder, Want};
use super::graph::Frame;
use super::hands::{Hold, Spot, paint_of};
use super::kinds::{OUTPUT, VALUES, WHOLE};
use super::{Easel, tidy, view};
use crate::blocks::View;
use crate::work::Work;
use thrust_ui::{Stroke, Typed, Ui};

const MARGIN: f32 = 16.0;

impl Easel {
    pub(super) fn menu(&mut self, work: &Work, spot: Option<Spot>, at: [f32; 2], own: [f32; 2]) {
        let mut deeds = vec![Deed::Find];
        let want = match spot {
            Some(Spot::Node(id)) => {
                if !self.picked.contains(&id) {
                    self.picked = vec![id];
                }
                let Some(node) = self.graph.node(id) else { return };
                deeds.clear();
                if node.kind.id == OUTPUT {
                    deeds.extend([Deed::Fold, Deed::Usual, Deed::Above, Deed::Arrange, Deed::Home]);
                } else {
                    deeds.push(Deed::Watch);
                    if VALUES.contains(&node.kind.id) {
                        deeds.push(Deed::Setting);
                    }
                    deeds.extend([Deed::Off, Deed::Fold, Deed::Duplicate, Deed::Copy, Deed::Cut]);
                    deeds.extend([Deed::Usual, Deed::Unlink, Deed::Above, Deed::Frame]);
                    deeds.extend([Deed::Dissolve, Deed::Delete]);
                    if node.kind.id == WHOLE {
                        deeds.retain(|deed| ![Deed::Duplicate, Deed::Copy, Deed::Cut].contains(deed));
                    }
                }
                Want::Node(id)
            }
            Some(Spot::Wire(wire)) => {
                deeds = vec![Deed::Between, Deed::Unlink];
                Want::Wire(wire)
            }
            Some(Spot::Frame(index) | Spot::Corner(index)) => {
                deeds = vec![Deed::Rename, Deed::Paint, Deed::Delete];
                Want::Frame(index)
            }
            _ => {
                if self.copied.is_some() {
                    deeds.push(Deed::Paste);
                }
                deeds.extend([Deed::All, Deed::Frame, Deed::Arrange, Deed::Home]);
                Want::Ground(own)
            }
        };
        self.finder = Some(Finder::menu(at, want, &deeds, work.language));
    }

    pub(super) fn follow(&mut self, ui: &mut Ui, work: &mut Work, want: Want, answer: Answer, view: &View) {
        let at = ui.pointer.at;
        match (want, answer) {
            (
                Want::Add(place) | Want::Wired(place, _) | Want::Between(place, _),
                Answer::Kind(kind, pick),
            ) => {
                self.plant(kind, pick, want, [place[0], place[1] - view::HEAD * 0.5]);
                work.desk.focused = true;
            }
            (Want::Pick(id), Answer::Choice(pick)) => {
                if let Some(node) = self.graph.node_mut(id) {
                    node.pick = pick;
                    self.dirty = true;
                }
            }
            (Want::Rename(index), Answer::Text(text)) => {
                if let Some(frame) = self.graph.frames.get_mut(index) {
                    frame.text = text;
                    self.dirty = true;
                }
            }
            (Want::Wire(wire), Answer::Deed(Deed::Unlink)) => {
                self.graph.wires.retain(|known| *known != wire);
                self.dirty = true;
            }
            (Want::Wire(wire), Answer::Deed(Deed::Between)) => {
                let own = view.inside(at);
                let place = [own[0] - view::WIDE * 0.5, own[1]];
                let want = Want::Between(place, wire);
                self.finder = Some(Finder::add(at, want, &self.graph, work.language));
            }
            (Want::Frame(index), Answer::Deed(deed)) => match deed {
                Deed::Rename => {
                    let text = self.graph.frames.get(index).map(|frame| frame.text.clone());
                    let text = text.unwrap_or_default();
                    self.finder = Some(Finder::words(at, Want::Rename(index), &text));
                }
                Deed::Paint => {
                    if let Some(frame) = self.graph.frames.get_mut(index) {
                        let own = paint_of(frame.paint);
                        let next = (1..=u8::MAX).map(|step| frame.paint.wrapping_add(step));
                        frame.paint = next.take(8).find(|paint| paint_of(*paint) != own).unwrap_or(0) % 6;
                        self.dirty = true;
                    }
                }
                _ => {
                    if index < self.graph.frames.len() {
                        self.graph.frames.remove(index);
                        self.dirty = true;
                    }
                }
            },
            (Want::Node(_), Answer::Deed(deed)) => self.deed(ui, work, deed, view.inside(at)),
            (Want::Ground(own), Answer::Deed(deed)) => self.deed(ui, work, deed, own),
            _ => {}
        }
    }

    fn deed(&mut self, ui: &mut Ui, work: &Work, deed: Deed, own: [f32; 2]) {
        let picked = self.picked.clone();
        let chosen = |id: u32| picked.contains(&id);
        match deed {
            Deed::Find => {
                let want = Want::Add(own);
                self.finder = Some(Finder::add(ui.pointer.at, want, &self.graph, work.language));
                return;
            }
            Deed::Home => {
                self.homing = true;
                return;
            }
            Deed::All => {
                self.picked = self.graph.nodes.iter().map(|node| node.id).collect();
                return;
            }
            Deed::Above => {
                for id in picked {
                    let above = self.graph.above(id);
                    self.picked.extend(above);
                }
                self.picked.sort_unstable();
                self.picked.dedup();
                return;
            }
            Deed::Watch => {
                let own = picked.last().copied();
                let output = own
                    .and_then(|id| self.graph.node(id))
                    .is_none_or(|node| node.kind.id == OUTPUT);
                self.watched = own.filter(|_| !output && self.watched != own);
                return;
            }
            Deed::Copy | Deed::Cut => {
                let part = self.graph.part(&picked);
                if part.nodes.is_empty() {
                    return;
                }
                self.copied = Some(part);
                if deed == Deed::Copy {
                    return;
                }
                self.graph.remove(&picked);
            }
            Deed::Duplicate => {
                let part = self.graph.part(&picked);
                self.picked = self.graph.insert(&part, [28.0, 28.0]);
            }
            Deed::Paste => {
                let Some(part) = self.copied.take() else { return };
                let low = part.nodes.iter().fold([f32::MAX; 2], |low, node| {
                    [low[0].min(node.at[0]), low[1].min(node.at[1])]
                });
                self.picked = self.graph.insert(&part, [own[0] - low[0], own[1] - low[1]]);
                self.copied = Some(part);
            }
            Deed::Delete => self.graph.remove(&picked),
            Deed::Dissolve => picked.iter().for_each(|id| self.graph.dissolve(*id)),
            Deed::Off | Deed::Fold => {
                let nodes = self.graph.nodes.iter_mut();
                let mut nodes: Vec<_> = nodes.filter(|node| chosen(node.id)).collect();
                if deed == Deed::Off {
                    let on = nodes.iter().any(|node| !node.off);
                    for node in &mut nodes {
                        node.off = on && node.kind.id != OUTPUT;
                    }
                } else {
                    let on = nodes.iter().any(|node| !node.shut);
                    nodes.iter_mut().for_each(|node| node.shut = on);
                }
            }
            Deed::Usual => {
                for node in self.graph.nodes.iter_mut().filter(|node| chosen(node.id)) {
                    node.values = node.kind.ins.iter().map(|input| input.usual).collect();
                }
            }
            Deed::Setting => {
                let Some(node) = picked.last().and_then(|id| self.graph.node(*id)) else {
                    return;
                };
                if !VALUES.contains(&node.kind.id) {
                    return;
                }
                let id = node.id;
                if node.name.is_empty() {
                    self.name(id, "my value");
                    self.naming = Some(id);
                    let name = self.graph.node(id).map(|node| node.name.clone());
                    ui.focus(("shade-word", id), &name.unwrap_or_default());
                } else {
                    self.name(id, "");
                }
            }
            Deed::Unlink => {
                let wires = &mut self.graph.wires;
                wires.retain(|wire| !chosen(wire.from.0) && !chosen(wire.to.0));
            }
            Deed::Frame => {
                let cards = self.cards();
                let around = view::bounds(&cards, &picked).filter(|_| !picked.is_empty());
                let rect = around.map_or([own[0], own[1], 320.0, 220.0], |bounds| {
                    [
                        bounds.x - MARGIN,
                        bounds.y - MARGIN - view::HEAD,
                        bounds.w + MARGIN * 2.0,
                        bounds.h + MARGIN * 2.0 + view::HEAD,
                    ]
                });
                self.graph.frames.push(Frame {
                    rect,
                    text: String::new(),
                    paint: (self.graph.frames.len() % 6) as u8,
                });
                let want = Want::Rename(self.graph.frames.len() - 1);
                self.finder = Some(Finder::words(ui.pointer.at, want, ""));
            }
            Deed::Arrange => {
                tidy::arrange(&mut self.graph, &picked);
                self.homing = picked.len() < 2;
            }
            Deed::Between | Deed::Rename | Deed::Paint => return,
        }
        let left: Vec<u32> = self.graph.nodes.iter().map(|node| node.id).collect();
        self.picked.retain(|id| left.contains(id));
        self.dirty = true;
    }

    pub(super) fn keys(&mut self, ui: &mut Ui, work: &mut Work, view: &View) -> Option<bool> {
        let own = view.inside(ui.pointer.at);
        let mut travel = None;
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
                    self.picked.clear();
                    (self.hold, self.watched) = (Hold::None, None);
                    continue;
                }
                Typed::Delete | Typed::Backspace if modifiers.shift => Deed::Dissolve,
                Typed::Delete | Typed::Backspace => Deed::Delete,
                Typed::Shortcut('d') => Deed::Duplicate,
                Typed::Shortcut('c') => Deed::Copy,
                Typed::Shortcut('x') => Deed::Cut,
                Typed::Shortcut('v') => Deed::Paste,
                Typed::Shortcut('a') => Deed::All,
                Typed::Text(letter) => match letter.to_ascii_lowercase() {
                    'a' | ' ' => Deed::Find,
                    'c' => Deed::Frame,
                    'h' => Deed::Fold,
                    'l' => Deed::Above,
                    'm' => Deed::Off,
                    'q' => Deed::Arrange,
                    's' => Deed::Setting,
                    'v' => Deed::Watch,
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
            self.deed(ui, work, deed, own);
        }
        travel
    }
}

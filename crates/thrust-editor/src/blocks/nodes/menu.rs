use super::super::ask::{self, Ask, Deed, Want};
use super::super::canvas::plain;
use super::super::tree::{self, Spot, is_value};
use super::super::{Bench, Known};
use super::Hit;
use super::links::{self, Pin};
use super::net::pin_child;
use thrust_play_build::blocks::{Block, Program, Stack};
use thrust_ui::Ui;

impl Bench {
    pub(super) fn click_node(
        &mut self,
        ui: &Ui,
        program: &mut Program,
        known: &Known,
        (hit, doubled): (Option<Hit>, bool),
        own: [f32; 2],
    ) -> bool {
        let at = ui.pointer.at;
        let shift = ui.pointer.modifiers.shift;
        match hit {
            Some(Hit::Fold(node)) => return self.fold(program, &[node]),
            Some(Hit::Slot(node, number)) if !shift => {
                self.net.picked = vec![node];
                let Some(place) = links::find(program, node) else {
                    return false;
                };
                let block = tree::get(program, &place);
                if let Some((slot, text)) =
                    block.and_then(|block| Some((block.slot(number), plain(&block.slots[number])?)))
                {
                    let rows = ask::choices(slot, program, known);
                    let corner = [at[0] - 20.0, at[1] + 14.0];
                    self.ask = Some(Ask::fill(
                        corner,
                        (place, number),
                        (slot, text),
                        rows,
                        self.language,
                    ));
                }
            }
            Some(Hit::Node(node)) if doubled => self.net.picked = links::family(program, node),
            Some(Hit::Node(node)) if !shift => self.net.picked = vec![node],
            Some(Hit::Note(index)) if doubled => {
                let text = program.notes[index].text.clone();
                self.ask = Some(Ask::words(at, Want::Note(index), &text));
            }
            None if doubled => self.ask = Some(Ask::finder(at, Spot::Free(own), self.language)),
            _ => {}
        }
        false
    }

    pub fn drop_on_nodes(&mut self, program: &mut Program, mut block: Block, corner: [f32; 2], at: [f32; 2]) {
        let mut own = vec![{
            block.seat.at = Some(corner.map(f32::round));
            block
        }];
        links::apart(program, &mut own);
        let seat = own[0].seat.at.unwrap_or_default();
        let value = is_value(&own[0]);
        program.stacks.push(Stack {
            at: seat,
            blocks: own,
        });
        self.net.picked = vec![seat];
        if let Some(into) = self.landing.take() {
            self.net.room = links::insert(program, into, seat);
        } else if value && let Some(pin) = self.slot_under(at) {
            let _ = links::link(program, Pin::Value(seat), pin);
        }
    }

    fn slot_under(&self, at: [f32; 2]) -> Option<Pin> {
        let slots = self.slots.iter();
        slots
            .rev()
            .find(|(place, _)| place.contains(at))
            .map(|(_, pin)| *pin)
    }

    pub(super) fn net_menu(
        &mut self,
        program: &Program,
        hit: Option<Hit>,
        (at, own): ([f32; 2], [f32; 2]),
        word: impl Fn(&'static str) -> &'static str,
    ) {
        let (want, deeds) = match hit {
            Some(Hit::Node(node) | Hit::Slot(node, _) | Hit::Fold(node)) => {
                if !self.net.picked.contains(&node) {
                    self.net.picked = vec![node];
                }
                let mut deeds = Vec::new();
                if let Some(Hit::Slot(node, slot)) = hit
                    && let Some(block) = links::get(program, node)
                {
                    self.net.picked = vec![node];
                    if block.slot(slot).takes_blocks() {
                        deeds.push(Deed::Value(slot));
                    }
                    deeds.push(Deed::Usual(slot));
                }
                deeds.extend([Deed::Duplicate, Deed::Copy, Deed::Cut, Deed::Fold]);
                if self.net.picked.len() > 1 {
                    deeds.extend([Deed::Row, Deed::Column, Deed::Arrange]);
                }
                if let [lone] = self.net.picked.as_slice() {
                    deeds.extend(links::get(program, *lone).and_then(ask::file_deed));
                }
                deeds.extend([Deed::Linked, Deed::Note, Deed::Unlink, Deed::Delete]);
                (Want::Nodes(own), deeds)
            }
            Some(Hit::Wire(pin)) => {
                let mut deeds = Vec::new();
                if pin.is_flow() {
                    deeds.push(Deed::Between);
                }
                let child = links::get(program, pin_child(program, pin));
                if child.is_some_and(|block| !block.seat.bends.is_empty()) {
                    deeds.push(Deed::Straight);
                }
                deeds.push(Deed::Unlink);
                (Want::Strand(pin, own), deeds)
            }
            Some(Hit::Pin(pin)) => (Want::Strand(pin, own), vec![Deed::Unlink]),
            Some(Hit::Bend(node, index)) => (Want::Bend(node, index), vec![Deed::Delete]),
            Some(Hit::Note(index) | Hit::Corner(index)) => {
                (Want::Note(index), vec![Deed::Rename, Deed::Paint, Deed::Delete])
            }
            None => {
                let mut deeds = vec![Deed::Find];
                if !self.net.copied.is_empty() {
                    deeds.push(Deed::Paste);
                }
                deeds.extend([Deed::Note, Deed::All, Deed::Arrange, Deed::Home]);
                (Want::Ground(own), deeds)
            }
        };
        self.ask = Some(Ask::menu(at, want, &deeds, word));
    }
}

use super::*;
use crate::document::fresh_edition;

#[derive(Clone, Debug)]
pub enum Trace {
    Moved(String, String),
    Script(PathBuf, PathBuf),
    Material(String, String),
    Made(String),
    Binned(Spot, PathBuf),
}

#[derive(Default)]
pub struct Steps {
    undo: Vec<(u64, Trace)>,
    redo: Vec<(u64, Trace)>,
    pub(super) fresh: Option<Trace>,
}

impl Steps {
    pub(super) fn keep(&mut self) {
        if let Some(trace) = self.fresh.take() {
            self.undo.push((fresh_edition(), trace));
            self.redo.clear();
        }
    }
}

impl Work {
    fn is_file_next(&self, back: bool) -> bool {
        let [undo, redo] = self.document.orders();
        if back {
            let own = self.steps.undo.last().map(|(order, _)| *order);
            return own > undo;
        }
        let own = self.steps.redo.last().map(|(order, _)| *order);
        own.is_some_and(|own| Some(own) > undo && redo.is_none_or(|redo| own < redo))
    }

    pub fn can_travel(&self, back: bool) -> bool {
        let [undo, redo] = self.document.orders();
        self.is_file_next(back) || if back { undo } else { redo }.is_some()
    }

    pub(in crate::work) fn travel(&mut self, back: bool) {
        if !self.is_file_next(back) {
            let names = self.names();
            let messages = if back {
                self.document.undo()
            } else {
                self.document.redo()
            };
            self.commit(messages);
            let now = self.names();
            let other = |(id, old): (u32, String)| {
                let new = now.get(&id).filter(|new| **new != old)?;
                Some([old, new.clone()])
            };
            let changed: Vec<_> = names.into_iter().filter_map(other).collect();
            if let [[old, new]] = &changed[..] {
                self.rename_in_code([old, new]);
            }
            return;
        }
        let steps = &mut self.steps;
        steps.fresh = None;
        let from = if back { &mut steps.undo } else { &mut steps.redo };
        let Some((order, trace)) = from.pop() else { return };
        let name = match &trace {
            Trace::Moved(old, new) => last(if back { old } else { new }).to_owned(),
            Trace::Script(old, new) => stem(if back { old } else { new }),
            Trace::Material(old, new) => if back { old } else { new }.clone(),
            Trace::Made(path) => last(path).to_owned(),
            Trace::Binned(spot, _) => self.label_of(spot),
        };
        let outcome = if back {
            self.take_back(&trace)
        } else {
            self.do_again(&trace)
        };
        let fresh = self.steps.fresh.take();
        let failed = outcome.is_err();
        if let Err(error) = outcome {
            self.tell_trouble(error);
        }
        if failed && fresh.is_none() {
            if self.can_repeat(&trace, back) {
                let from = if back {
                    &mut self.steps.undo
                } else {
                    &mut self.steps.redo
                };
                from.push((order, trace));
            }
            return;
        }
        let trace = match fresh {
            Some(fresh) if !back => fresh,
            _ => trace,
        };
        let to = if back {
            &mut self.steps.redo
        } else {
            &mut self.steps.undo
        };
        to.push((order, trace));
        if failed {
            return;
        }
        let word = self.t(if back { "undo.file" } else { "redo.file" });
        self.tell(format!("{word}: {name}"), Mood::Good);
    }

    fn names(&self) -> std::collections::HashMap<u32, String> {
        let things = self.document.state.things.iter();
        things.map(|thing| (thing.id, thing.name().to_owned())).collect()
    }

    fn can_repeat(&self, trace: &Trace, back: bool) -> bool {
        let root = &self.project.root;
        let has = |name: &String| self.document.state.materials.contains_key(name);
        match trace {
            Trace::Moved(old, new) => root.join(if back { new } else { old }).exists(),
            Trace::Script(old, new) => if back { new } else { old }.exists(),
            Trace::Material(old, new) => has(if back { new } else { old }),
            Trace::Made(path) => !back || root.join(path).exists(),
            Trace::Binned(_, kept) if back => kept.exists(),
            Trace::Binned(Spot::Material(name), _) => has(name),
            Trace::Binned(spot, _) => self.path_of(spot).exists(),
        }
    }

    fn take_back(&mut self, trace: &Trace) -> Result<()> {
        match trace {
            Trace::Moved(old, new) => self.relocate(new, old),
            Trace::Script(old, new) => self.carry_script(new, old),
            Trace::Material(old, new) => self.rename_spot(Spot::Material(new.clone()), old),
            Trace::Made(path) => self.delete_spot(Spot::Folder(path.clone())),
            Trace::Binned(_, kept) => {
                let place = self.binned.iter().position(|(_, own)| own == kept);
                place.map_or(Ok(()), |place| self.bring_back(place))
            }
        }
    }

    fn do_again(&mut self, trace: &Trace) -> Result<()> {
        match trace {
            Trace::Moved(old, new) => self.relocate(old, new),
            Trace::Script(old, new) => self.carry_script(old, new),
            Trace::Material(old, new) => self.rename_spot(Spot::Material(old.clone()), new),
            Trace::Made(path) => self.make_folder(path.clone()),
            Trace::Binned(spot, _) => self.delete_spot(spot.clone()),
        }
    }
}

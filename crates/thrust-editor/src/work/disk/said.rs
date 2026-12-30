use super::*;
use crate::mentions::{self, Change, Part, Sort};

impl Work {
    pub(super) fn mend_code(
        &mut self,
        swap: Option<&Swap>,
        prefabs: &[(String, String)],
        script: Option<[&Path; 2]>,
    ) -> Result<()> {
        let part = |path: &Path| thrust_play_build::blocks::part_name(&stem(path));
        let names = script.map(|both| both.map(part));
        let stems = script.map(|both| both.map(stem));
        let own = script
            .and_then(|[_, goal]| self.text_of(goal))
            .unwrap_or_default();
        let change = Change {
            swap,
            prefabs,
            thing: None,
            part: names
                .as_ref()
                .zip(stems.as_ref())
                .map(|([old, new], stems)| Part {
                    old,
                    new,
                    stems: [&stems[0], &stems[1]],
                    own: &own,
                }),
        };
        self.rewrite(&change, script)
    }

    fn rewrite(&mut self, change: &Change, script: Option<[&Path; 2]>) -> Result<()> {
        let scripts = self.scripts.iter().map(|(path, _)| path);
        let paths: Vec<_> = scripts
            .chain(&self.rules)
            .chain(&self.minds)
            .chain(&self.tests)
            .cloned()
            .collect();
        let mut changed = Vec::new();
        for mut path in paths {
            if let Some([old, new]) = script
                && path == old
            {
                new.clone_into(&mut path);
            }
            let Some(before) = self.text_of(&path) else {
                continue;
            };
            let Some(after) = change.mend(Tongue::of(&path), &before) else {
                continue;
            };
            if self.put_text(&path, &before, &after)? {
                changed.push(last(&path.to_string_lossy().replace('\\', "/")).to_owned());
            }
        }
        self.desk.save()?;
        if !changed.is_empty() {
            let text = format!("{}: {}", self.t("desk.renamed"), changed.join(", "));
            self.tell(text, Mood::Good);
        }
        Ok(())
    }

    pub(in crate::work) fn rename_in_code(&mut self, [old, new]: [&str; 2]) {
        let numbered = |name: &str| {
            let number = name.strip_prefix(old).and_then(|rest| rest.strip_prefix(' '));
            number.is_some_and(|own| !own.is_empty() && own.bytes().all(|sign| sign.is_ascii_digit()))
        };
        let mut names = self.document.state.things.iter().map(|thing| thing.name());
        let here = names.any(|name| name == old || numbered(name));
        if here || old.is_empty() || new.is_empty() || old == new {
            return;
        }
        let scenes = self.scenes.iter().filter(|name| **name != self.scene);
        let scenes = scenes.map(|name| self.project.scene_path(name));
        let named = [format!("\"text\": {old:?}"), format!("\"text\":{old:?}")];
        let lives = scenes.chain(self.prefabs.iter().cloned()).any(|path| {
            let text = std::fs::read_to_string(path).unwrap_or_default();
            named.iter().any(|named| text.contains(named))
        });
        if !lives {
            let change = Change {
                swap: None,
                prefabs: &[],
                part: None,
                thing: Some([old, new]),
            };
            if let Err(error) = self.rewrite(&change, None) {
                return self.tell(error.message, Mood::Bad);
            }
        }
        self.mind_scripts([old, new]);
    }

    pub fn file_here(&self) -> Option<Spot> {
        let page = self.desk.pages.get(self.desk.shown)?;
        let (text, caret) = (&page.text.text, page.text.caret);
        let (sort, own) = mentions::at(Tongue::of(&page.path), text, caret)?;
        let prefab = || self.prefabs.iter().find(|path| stem(path) == own).cloned();
        let script = |name: &str| {
            let part = |path: &Path| thrust_play_build::blocks::part_name(&stem(path));
            let mut all = self.scripts.iter().map(|(path, _)| path);
            all.find(|path| part(path) == name).cloned().map(Spot::Script)
        };
        match sort {
            Sort::Scene if self.scenes.iter().any(|name| name == own) => Some(Spot::Scene(own.to_owned())),
            Sort::Prefab => prefab().map(Spot::Prefab),
            Sort::Material if self.document.state.materials.contains_key(own) => {
                Some(Spot::Material(own.to_owned()))
            }
            Sort::Word => script(own),
            _ if self.assets.iter().any(|name| name == own) => Some(Spot::Asset(own.to_owned())),
            _ => script(mentions::part_at(text, caret)),
        }
    }

    pub(in crate::work) fn rename_here(&mut self) {
        match self.file_here() {
            Some(spot) => {
                self.desk.focused = false;
                self.act(Act::Ask(crate::palette::Mode::Name(spot)));
            }
            None => self.tell(self.t("desk.rename.none").to_owned(), Mood::Bad),
        }
    }
}

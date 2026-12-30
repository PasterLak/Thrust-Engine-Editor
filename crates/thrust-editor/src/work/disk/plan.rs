use super::*;
use crate::mentions::Change;
use std::collections::BTreeMap;
use thrust_play::copies;
use thrust_play_build::blocks::packs;

pub(super) struct Plan {
    pub files: Vec<(PathBuf, String)>,
    pub code: Vec<(PathBuf, String)>,
}

pub(super) type Pairs = [(String, String)];

fn mended(path: &Path, swap: Option<&Swap>, prefabs: &Pairs) -> Result<Option<String>> {
    let text = std::fs::read_to_string(path).map_err(Error::wrap("editor.rename", path.display()))?;
    let linked = prefabs.iter().any(|(old, _)| text.contains(old));
    let concerned = swap.filter(|swap| swap.concerns(&text));
    if !linked && concerned.is_none() {
        return Ok(None);
    }
    let mut value: Value =
        serde_json::from_str(&text).map_err(Error::wrap("editor.rename", path.display()))?;
    let mut changed = false;
    for (old, new) in prefabs {
        changed |= copies::rename(&mut value, old, new);
    }
    changed |= concerned.is_some_and(|swap| swap.mend(&mut value));
    Ok(changed.then(|| format!("{value:#}\n")))
}

pub(super) fn follow(path: &Path, from: &Path, to: &Path) -> PathBuf {
    match path.strip_prefix(from) {
        Ok(rest) if rest.as_os_str().is_empty() => to.to_owned(),
        Ok(rest) => to.join(rest),
        Err(_) => path.to_owned(),
    }
}

impl Plan {
    pub fn moved(mut self, from: &Path, to: &Path) -> Self {
        for (path, _) in self.files.iter_mut().chain(&mut self.code) {
            *path = follow(path, from, to);
        }
        self
    }

    pub fn write(&self, batch: &mut Batch) -> Result<()> {
        let mut all = self.files.iter().chain(&self.code);
        all.try_for_each(|(path, text)| batch.write(path, text))
    }
}

impl Work {
    pub(super) fn plan_swap(&self, swap: Option<&Swap>, prefabs: &Pairs, code: &[Change]) -> Result<Plan> {
        let open = self.project.scene_path(&self.scene);
        let scenes = self.scenes.iter().map(|name| self.project.scene_path(name));
        let paths = scenes.chain(self.prefabs.iter().cloned());
        let mut files = Vec::new();
        for path in paths.filter(|path| *path != open && path.is_file()) {
            if let Some(text) = mended(&path, swap, prefabs)? {
                files.push((path, text));
            }
        }
        Ok(Plan {
            files,
            code: self.plan_code(code),
        })
    }

    fn plan_code(&self, changes: &[Change]) -> Vec<(PathBuf, String)> {
        let scripts = self.scripts.iter().map(|(path, _)| path);
        let paths = scripts.chain(&self.rules).chain(&self.minds).chain(&self.tests);
        let mut found = Vec::new();
        for path in paths {
            let Ok(before) = std::fs::read_to_string(path) else {
                continue;
            };
            let tongue = Tongue::of(path);
            let text = changes.iter().fold(before.clone(), |text, change| {
                change.mend(tongue, &text).unwrap_or(text)
            });
            if text != before {
                found.push((path.clone(), text));
            }
        }
        found
    }

    pub(super) fn plan_block(&self, plan: &mut Plan, old: &Path, new: &Path) -> Result<bool> {
        let [from, to] = [old, new].map(packs::id_of);
        if !packs::is_pack(old) || !packs::is_pack(new) || from == to {
            return Ok(false);
        }
        let mut code: BTreeMap<_, _> = std::mem::take(&mut plan.code).into_iter().collect();
        let scripts = self.scripts.iter().map(|(path, _)| path.clone());
        let scripts = scripts.filter(|path| path.extension().is_some_and(|end| end == "blocks"));
        for path in scripts.chain(packs::files(&self.project.root)) {
            let text = match code.get(&path) {
                Some(text) => text.clone(),
                None => std::fs::read_to_string(&path).map_err(Error::wrap("editor.read", path.display()))?,
            };
            let next = packs::renamed(&text, &from, &to);
            if next != text {
                code.insert(path, next);
            }
        }
        plan.code = code.into_iter().collect();
        Ok(true)
    }

    pub(super) fn meet_code(&mut self, plan: &Plan) {
        let mut names = Vec::new();
        for (path, text) in &plan.code {
            self.desk.meet(path, text, self.now);
            names.push(last(&path.to_string_lossy().replace('\\', "/")).to_owned());
        }
        if !names.is_empty() {
            let text = format!("{}: {}", self.t("desk.renamed"), names.join(", "));
            self.tell(text, Mood::Good);
        }
    }

    pub(super) fn change_code(&mut self, change: Change) -> Result<()> {
        self.desk.save()?;
        let plan = Plan {
            files: Vec::new(),
            code: self.plan_code(&[change]),
        };
        Batch::all(|batch| plan.write(batch))?;
        self.meet_code(&plan);
        Ok(())
    }
}

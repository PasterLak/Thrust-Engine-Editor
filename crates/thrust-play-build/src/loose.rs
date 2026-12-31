use crate::blocks::{self, Program, Type, Variable};
use crate::lua::{self, Sheet, Start, module_of};
use crate::told;
use crate::tongues;
use std::path::Path;

pub type Mistake = (usize, u32, String);

#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    pub module: String,
    pub shape: String,
    pub part: Option<String>,
    pub fields: Vec<(String, Start)>,
    pub program: Option<Program>,
    pub lua: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Loose {
    pub pages: Vec<Page>,
    pub shared: Vec<(String, Start)>,
}

pub fn runs(path: &Path) -> bool {
    tongues::is_blocks(path) || tongues::is_table(path)
}

fn start(variable: &Variable) -> Start {
    let text = &variable.start;
    match variable.kind {
        Type::Flag => Start::Flag(matches!(text.as_str(), "yes" | "true")),
        Type::Number => {
            let value = text.trim().parse::<f32>().ok();
            Start::Number(value.filter(|value| value.is_finite()).unwrap_or(0.0))
        }
        Type::Text => Start::Text(text.clone()),
        Type::List => {
            let items = text.split(',').map(str::trim).filter(|item| !item.is_empty());
            Start::List(items.map(str::to_owned).collect())
        }
    }
}

fn of_sheet(sheet: &Sheet, part: String) -> Page {
    let fields = sheet.fields.iter().zip(&sheet.starts);
    Page {
        module: String::new(),
        shape: sheet.shape.clone(),
        part: sheet.is_part.then_some(part),
        fields: fields
            .map(|((name, ..), start)| (name.clone(), start.clone()))
            .collect(),
        program: None,
        lua: None,
    }
}

fn of_program(program: Program, part: String) -> Result<Page, String> {
    let mut fields: Vec<(String, Start)> = Vec::new();
    for variable in program.variables.iter().filter(|own| !own.shared) {
        let name = blocks::field(&variable.name);
        if fields.iter().any(|(known, _)| *known == name) {
            return Err(format!("two variables are named `{}`", variable.name));
        }
        fields.push((name, start(variable)));
    }
    Ok(Page {
        module: String::new(),
        shape: String::new(),
        part: Some(part),
        fields,
        program: Some(program),
        lua: None,
    })
}

pub fn speak(path: &Path, text: &str) -> Result<Option<String>, String> {
    if !tongues::is_blocks(path) || !(text.contains("\"lua") || text.contains("\"own:")) {
        return Ok(None);
    }
    let program = Program::read(text)?;
    let name = blocks::part_name(&path.file_stem().unwrap_or_default().to_string_lossy());
    Ok(program
        .has_lua()
        .then(|| blocks::to_lua::to_lua(&name, &program).text))
}

fn sheets(files: &[(&Path, &str, bool)]) -> Result<Vec<Option<Sheet>>, Mistake> {
    let places = (0..files.len()).filter(|index| files[*index].2 || tongues::is_table(files[*index].0));
    let places: Vec<_> = places.collect();
    let names: Vec<_> = places.iter().map(|index| module_of(files[*index].0)).collect();
    let texts = names.iter().zip(&places);
    let texts: Vec<_> = texts
        .map(|(name, index)| (name.as_str(), files[*index].1))
        .collect();
    let found =
        lua::read(&texts).map_err(|(index, trouble)| (places[index], trouble.line as u32, trouble.text))?;
    let mut all: Vec<_> = files.iter().map(|_| None).collect();
    for (index, sheet) in places.into_iter().zip(found) {
        all[index] = Some(sheet);
    }
    Ok(all)
}

pub fn read(files: &[(&Path, &str)]) -> Result<Loose, Mistake> {
    let (found, wanted) = scan(files, &[])?;
    let known: Vec<_> = found.shared.iter().map(|(name, _)| name.clone()).collect();
    for (index, wanted) in wanted.iter().enumerate() {
        if let Some(trouble) = told::missing(wanted, &known) {
            return Err((index, trouble.line as u32, trouble.text));
        }
    }
    Ok(found)
}

type Wanted = Vec<(String, usize)>;

pub fn scan(files: &[(&Path, &str)], others: &[(&Path, &str)]) -> Result<(Loose, Vec<Wanted>), Mistake> {
    let mut pages: Vec<Page> = Vec::new();
    let mut shared: Vec<Variable> = Vec::new();
    let (mut spoken, mut tales) = (Vec::new(), Vec::new());
    for (index, (path, text)) in files.iter().enumerate() {
        spoken.push(speak(path, text).map_err(|text| (index, 1, text))?);
        let tale = told::tell(path, text);
        tales.push(tale.map_err(|trouble| (index, trouble.line as u32, trouble.text))?);
    }
    let paths = files.iter().map(|(path, _)| *path);
    let told: Vec<_> = paths.zip(&tales).collect();
    let trouble = told::foreign(&told).or_else(|| told::lost_call(&told, &told::outer(others)));
    if let Some((index, trouble)) = trouble {
        return Err((index, trouble.line as u32, trouble.text));
    }
    let own: Vec<_> = files
        .iter()
        .zip(spoken.iter().zip(&tales))
        .map(|((path, _), (lua, tale))| (*path, lua.as_deref().unwrap_or(&tale.text), lua.is_some()))
        .collect();
    let sheets = if files.is_empty() {
        Vec::new()
    } else {
        sheets(&own)?
    };
    for (index, (((path, text), sheet), lua)) in files.iter().zip(sheets).zip(spoken).enumerate() {
        let mistake = |text: String| (index, 1, text);
        let name = module_of(path);
        if pages.iter().any(|page| page.module == name) {
            return Err(mistake(format!("another script is named `{name}`")));
        }
        let part = blocks::part_name(&path.file_stem().unwrap_or_default().to_string_lossy());
        let (page, own) = if let Some(sheet) = sheet {
            (of_sheet(&sheet, part), sheet.shared)
        } else {
            let program = Program::read(text).map_err(mistake)?;
            let own = program.variables.iter().filter(|own| own.shared);
            let own = own.cloned().collect();
            (of_program(program, part).map_err(mistake)?, own)
        };
        if let Some(part) = &page.part
            && (crate::of_engine(part) || pages.iter().any(|page| page.part.as_ref() == Some(part)))
        {
            return Err(mistake(format!("a part named `{part}` exists already")));
        }
        for variable in own {
            let same = |known: &&Variable| blocks::field(&known.name) == blocks::field(&variable.name);
            match shared.iter().find(same) {
                Some(known) if known.kind != variable.kind => {
                    let (own, other) = (blocks::type_name(variable.kind), blocks::type_name(known.kind));
                    let name = &variable.name;
                    let text = format!("`{name}` is a {own} here and a {other} in another script");
                    return Err(mistake(text));
                }
                Some(_) => {}
                None => shared.push(variable),
            }
        }
        pages.push(Page {
            module: name,
            lua,
            ..page
        });
    }
    let shared = shared.iter();
    let shared = shared.map(|own| (blocks::field(&own.name), start(own))).collect();
    let wanted = tales.into_iter().map(|tale| tale.wanted).collect();
    Ok((Loose { pages, shared }, wanted))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn a_new_language_needs_only_its_row() {
        let files = [(Path::new("spin.tiny"), "have speed 45\nadd 2 to speed")];
        let found = read(&files).unwrap();
        assert_eq!(found.pages[0].part.as_deref(), Some("Spin"));
        assert_eq!(found.pages[0].fields, [("speed".into(), Start::Number(45.0))]);
        let wrong = read(&[(Path::new("spin.tiny"), "have speed 45\nfly")]);
        assert_eq!(wrong, Err((0, 2, "`fly` is not known".into())));
        assert!(runs(Path::new("spin.tiny")));
    }

    #[test]
    fn shared_functions_are_looked_up_in_all_files() {
        let tools = "shared function mix(one, two) { return (one + two) / 2 }";
        let told = |own: &str| {
            let files = [
                (Path::new("tools.thrust"), tools),
                (Path::new("hero.thrust"), own),
            ];
            read(&files).map(|found| {
                found
                    .pages
                    .iter()
                    .map(|page| page.part.clone())
                    .collect::<Vec<_>>()
            })
        };
        let ask = |call: &str| format!("speed = 1\nwhen start {{\n    speed = {call}\n}}");
        assert_eq!(told(&ask("Tools.mix(1, 2)")), Ok(vec![None, Some("Hero".into())]));
        let wrong = |call: &str| told(&ask(call)).unwrap_err();
        assert_eq!(
            wrong("Tool.mix(1, 2)"),
            (1, 3, "there is no script `Tool`".into())
        );
        assert_eq!(
            wrong("Tools.mix(1)"),
            (1, 3, "`Tools.mix` needs 2 values, not 1".into())
        );
        let (_, _, text) = wrong("Tools.mixx(1, 2)");
        assert!(
            text.starts_with("`Tools` has no shared function `mixx`") && text.contains("`mix`"),
            "{text}"
        );
    }

    #[test]
    fn a_shared_value_is_changed_by_its_owner_or_when_it_is_open() {
        let told = |owner: &str, other: &str| {
            let other = format!("shared coins\nmine = 1\nwhen start {{\n    {other}\n}}");
            let files = [
                (Path::new("shop.thrust"), owner),
                (Path::new("hero.thrust"), &other),
            ];
            read(&files).map(|found| found.shared.len())
        };
        let shop = "shared coins = 0\nwhen start { coins += 1 }";
        assert_eq!(told(shop, "mine = coins"), Ok(1));
        assert_eq!(told(&shop.replace("shared", "shared open"), "coins = 5"), Ok(1));
        let (file, line, text) = told(shop, "coins -= 1").unwrap_err();
        assert_eq!((file, line), (1, 4));
        assert!(text.starts_with("`coins` belongs to shop.thrust"), "{text}");
        assert_eq!(told("shared open = 0\nshared coins = 1", "mine = coins"), Ok(2));
    }

    #[test]
    fn lua_and_thrust_script_share_functions_and_checks() {
        let tools = "function common.mix(self, one, two)\n    return (one + two) / 2\nend\n";
        let half = "shared function half(value) { return value / 2 }";
        let told = |thrust: &str, lua: &str| {
            let lua = format!("local Dog = part {{ speed = 1 }}\nfunction Dog:update()\n    {lua}\nend");
            let thrust = format!("speed = 1\nwhen start {{\n    {thrust}\n}}");
            let files = [
                (Path::new("tools.lua"), tools),
                (Path::new("half.thrust"), half),
                (Path::new("hero.thrust"), &thrust),
                (Path::new("dog.lua"), &lua),
            ];
            read(&files).map(|found| found.pages.len())
        };
        let good = (
            "speed = Tools.mix(1, 2)",
            "self.speed = common(\"Half\").half(self, 3)",
        );
        assert_eq!(told(good.0, good.1), Ok(4));
        let wrong = |thrust: &str, lua: &str| told(thrust, lua).unwrap_err();
        assert_eq!(
            wrong("speed = Tools.mix(1)", good.1),
            (2, 3, "`Tools.mix` needs 2 values, not 1".into())
        );
        assert_eq!(
            wrong(good.0, "common(\"Half\").half(self)"),
            (3, 3, "`Half.half` needs 1 values, not 0".into())
        );
        assert_eq!(
            wrong(good.0, "common(\"Hald\").half(self, 1)"),
            (3, 3, "there is no script `Hald`".into())
        );
        assert!(
            wrong(good.0, "common(\"Tools\").mic(self, 1, 2)")
                .2
                .contains("`mix`")
        );
    }

    #[test]
    fn the_scripts_of_every_template_are_right() {
        let folders = ["../../templates", "../../tests/templates"];
        let folders = folders.map(|folder| Path::new(env!("CARGO_MANIFEST_DIR")).join(folder));
        let templates = folders
            .iter()
            .flat_map(|folder| std::fs::read_dir(folder).unwrap());
        let mut checked = 0;
        for template in templates.flatten() {
            let files: Vec<PathBuf> = crate::folder::all(&template.path());
            if files.is_empty() || !files.iter().all(|file| runs(file)) {
                continue;
            }
            let texts: Vec<_> = files
                .iter()
                .map(|file| std::fs::read_to_string(file).unwrap())
                .collect();
            let texts: Vec<_> = files
                .iter()
                .zip(&texts)
                .map(|(file, text)| (file.as_path(), text.as_str()))
                .collect();
            let mistake = read(&texts)
                .err()
                .map(|(index, line, text)| (&files[index], line, text));
            assert_eq!(mistake, None);
            checked += 1;
        }
        assert!(checked >= 5, "{checked}");
    }
}

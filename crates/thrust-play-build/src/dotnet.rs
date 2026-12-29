use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::{env, fs, io};

const RUNTIME: &str = "Microsoft.NETCore.App";
const LEAST: u32 = 8;
const UNUSED: [&str; 33] = [
    "Microsoft.",
    "System.ComponentModel",
    "System.Configuration",
    "System.Core",
    "System.Data",
    "System.Diagnostics.D",
    "System.Diagnostics.E",
    "System.Diagnostics.F",
    "System.Diagnostics.Text",
    "System.Diagnostics.TraceS",
    "System.Drawing",
    "System.Dynamic",
    "System.Formats",
    "System.IO.",
    "System.Linq.A",
    "System.Linq.E",
    "System.Linq.P",
    "System.Linq.Q",
    "System.Net",
    "System.Private.DataC",
    "System.Private.Uri",
    "System.Private.Xml",
    "System.Reflection.DispatchProxy",
    "System.Resources",
    "System.Runtime.Serialization",
    "System.Security",
    "System.Service",
    "System.Threading.Tasks.Dataflow",
    "System.Transactions",
    "System.ValueTuple",
    "System.Web",
    "System.Xml",
    "Windows",
];

pub struct Dotnet {
    pub root: PathBuf,
    major: u32,
    compiler: PathBuf,
    references: PathBuf,
}

fn version(name: &str) -> Option<Vec<u32>> {
    name.split('.').map(|part| part.parse().ok()).collect()
}

fn newest(folder: &Path, major: Option<u32>, has: &str) -> Option<(Vec<u32>, PathBuf)> {
    let entries = fs::read_dir(folder).ok()?.flatten();
    let known = entries.filter_map(|entry| Some((version(entry.file_name().to_str()?)?, entry.path())));
    known
        .filter(|(own, path)| {
            major.is_none_or(|major| own.first() == Some(&major)) && path.join(has).exists()
        })
        .max()
}

fn roots() -> Vec<PathBuf> {
    let named = |name: &str| env::var_os(name).map(PathBuf::from);
    let home = named("HOME").map(|home| home.join(".dotnet"));
    let program = named("ProgramFiles").map(|folder| folder.join("dotnet"));
    let usual =
        ["/usr/share/dotnet", "/usr/lib/dotnet", "/usr/local/share/dotnet"].map(|path| Some(path.into()));
    [named("DOTNET_ROOT"), program, home]
        .into_iter()
        .chain(usual)
        .flatten()
        .collect()
}

pub fn is_used(file: &str) -> bool {
    file == "Microsoft.Win32.Primitives.dll" || !UNUSED.iter().any(|start| file.starts_with(start))
}

pub fn find() -> Option<Dotnet> {
    roots().into_iter().find_map(at)
}

pub fn at(root: PathBuf) -> Option<Dotnet> {
    let compiler = "Roslyn/bincore/csc.dll";
    let (own, sdk) = newest(&root.join("sdk"), None, compiler)?;
    let major = *own.first().filter(|major| **major >= LEAST)?;
    newest(&root.join("shared").join(RUNTIME), Some(major), "")?;
    let (_, pack) = newest(&root.join("packs/Microsoft.NETCore.App.Ref"), Some(major), "ref")?;
    let references = pack.join(format!("ref/net{major}.0"));
    references.is_dir().then(|| Dotnet {
        root,
        major,
        compiler: sdk.join(compiler),
        references,
    })
}

fn shortened(sources: &[PathBuf], scripts: &Path) -> String {
    let root = scripts.parent().unwrap_or(scripts);
    let folders = sources.iter().filter_map(|source| source.parent());
    let folders: std::collections::BTreeSet<_> = folders.chain([scripts]).collect();
    let sure = |text: String| text.replace(',', ",,").replace('=', "==");
    let short = |folder: &&Path| {
        let own = folder
            .strip_prefix(root)
            .ok()?
            .to_string_lossy()
            .replace('\\', "/");
        let own = if own.is_empty() { ".".to_owned() } else { own };
        let long = folder.display().to_string();
        Some(format!("\"{}\"=\"{}\"", sure(long), sure(own)))
    };
    let all: Vec<_> = folders.iter().rev().filter_map(short).collect();
    all.join(",")
}

impl Dotnet {
    pub fn runtime(&self) -> Option<PathBuf> {
        let folder = self.root.join("shared").join(RUNTIME);
        newest(&folder, Some(self.major), "").map(|(_, path)| path)
    }

    pub fn host(&self) -> Option<PathBuf> {
        newest(&self.root.join("host/fxr"), Some(self.major), "").map(|(_, path)| path)
    }

    pub fn config(&self) -> String {
        format!(
            "{{ \"runtimeOptions\": {{ \"tfm\": \"net{0}.0\", \"framework\": {{ \"name\": \"{RUNTIME}\", \"version\": \"{0}.0.0\" }}, \"configProperties\": {{ \"System.GC.Concurrent\": false, \"System.Globalization.Invariant\": true }} }} }}",
            self.major
        )
    }

    pub fn compile(
        &self,
        sources: &[PathBuf],
        scripts: &Path,
        target: &Path,
        live: bool,
    ) -> io::Result<String> {
        let mut hasher = DefaultHasher::new();
        (&self.references, live).hash(&mut hasher);
        for source in sources {
            (source, fs::read(source)?).hash(&mut hasher);
        }
        let name = format!("Scripts_{:016x}", hasher.finish());
        let (library, stamp) = (target.join("Scripts.dll"), target.join("Scripts.stamp"));
        if library.is_file() && fs::read_to_string(&stamp).is_ok_and(|old| old == name) {
            return Ok(name);
        }
        let _ = fs::remove_file(&stamp);
        let fresh = target.join(format!("{name}.dll"));
        let mut lines = vec![
            format!("-optimize{}", if live { "-" } else { "+" }),
            "-nostdlib -target:library -unsafe -debug:embedded -deterministic -nullable:annotations"
                .to_owned(),
            "-langversion:latest -nowarn:0169,0649,8632 -warn:0".to_owned(),
            format!("-pathmap:{}", shortened(sources, scripts)),
            format!("-out:\"{}\"", fresh.display()),
        ];
        for entry in fs::read_dir(&self.references)?.flatten() {
            let file = entry.file_name().to_string_lossy().into_owned();
            if file.ends_with(".dll") && is_used(&file) {
                lines.push(format!("-r:\"{}\"", entry.path().display()));
            }
        }
        lines.extend(sources.iter().map(|source| format!("\"{}\"", source.display())));
        let orders = target.join("scripts.rsp");
        fs::write(&orders, lines.join("\n"))?;
        let program = self.root.join(format!("dotnet{}", env::consts::EXE_SUFFIX));
        let outcome = Command::new(program)
            .arg("exec")
            .arg(&self.compiler)
            .args(["-noconfig", "-nologo", "-utf8output"])
            .arg(format!("@{}", orders.display()))
            .env("DOTNET_CLI_UI_LANGUAGE", "en")
            .env("DOTNET_TieredPGO", "0")
            .stdin(Stdio::null())
            .output()?;
        if !outcome.status.success() {
            eprint!("{}", String::from_utf8_lossy(&outcome.stdout));
            eprint!("{}", String::from_utf8_lossy(&outcome.stderr));
            return Err(io::Error::other("the C# scripts have mistakes"));
        }
        fs::rename(fresh, library)?;
        fs::write(stamp, &name)?;
        Ok(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shipped_library_knows_scripts_by_their_place_in_the_project() {
        let root = Path::new("home").join("Game");
        let sources = [
            root.join("Forest").join("Boom.cs"),
            root.join("Top.cs"),
            PathBuf::from("target/Glue.cs"),
        ];
        let told = shortened(&sources, &root.join("scripts"));
        assert!(told.contains("=\"Forest\"") && told.contains("=\"scripts\"") && told.ends_with("=\".\""));
        assert!(!told.contains("target"));
    }
}

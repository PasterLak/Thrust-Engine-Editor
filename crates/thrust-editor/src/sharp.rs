use serde_json::Value;
use std::io::{Error, Result};
use std::path::Path;
use thrust_play_build::dotnet;

fn is_wanted(name: &str) -> bool {
    let tools = ["mscordac", "mscordbi", "mscorrc", "createdump", "clrgcexp"];
    dotnet::is_used(name)
        && !tools
            .iter()
            .any(|start| name.trim_start_matches("lib").starts_with(start))
}

fn thin(text: &[u8]) -> Result<Value> {
    let mut deps: Value = serde_json::from_slice(text)?;
    let targets = deps.get_mut("targets").and_then(Value::as_object_mut);
    let packs = targets.into_iter().flat_map(|targets| targets.values_mut());
    let packs = packs
        .filter_map(Value::as_object_mut)
        .flat_map(|packs| packs.values_mut());
    for lists in packs.filter_map(Value::as_object_mut) {
        for files in lists.values_mut().filter_map(Value::as_object_mut) {
            files.retain(|path, _| is_wanted(path.rsplit('/').next().unwrap_or(path)));
        }
    }
    Ok(deps)
}

pub fn pack(to: &Path, foreign: Option<&Path>) -> Result<()> {
    let missing = || Error::other("the .NET SDK is not found");
    let dotnet = crate::outfit::dotnet().ok_or_else(missing)?;
    let (host, runtime) = (
        dotnet.host().ok_or_else(missing)?,
        dotnet.runtime().ok_or_else(missing)?,
    );
    let name = |path: &Path| path.file_name().map(ToOwned::to_owned).unwrap_or_default();
    let (root, host, runtime) = match foreign {
        Some(root) => {
            let version = name(&runtime);
            let shared = root.join("shared/Microsoft.NETCore.App");
            (root, root.join("host/fxr").join(&version), shared.join(version))
        }
        None => (dotnet.root.as_path(), host, runtime),
    };
    if to.exists() {
        std::fs::remove_dir_all(to)?;
    }
    let hosts = to.join("host/fxr").join(name(&host));
    let folder = to.join("shared/Microsoft.NETCore.App").join(name(&runtime));
    std::fs::create_dir_all(&hosts)?;
    std::fs::create_dir_all(&folder)?;
    for entry in std::fs::read_dir(host)?.flatten() {
        std::fs::copy(entry.path(), hosts.join(entry.file_name()))?;
    }
    for entry in std::fs::read_dir(runtime)?.flatten() {
        let file = entry.file_name().to_string_lossy().into_owned();
        if file.ends_with(".deps.json") {
            let deps = thin(&std::fs::read(entry.path())?)?;
            std::fs::write(folder.join(file), deps.to_string())?;
        } else if is_wanted(&file) && entry.file_type()?.is_file() {
            std::fs::copy(entry.path(), folder.join(file))?;
        }
    }
    for text in ["LICENSE.txt", "ThirdPartyNotices.txt"] {
        let from = root.join(text);
        if from.is_file() {
            std::fs::copy(from, to.join(text))?;
        }
    }
    std::fs::write(to.join("game.runtimeconfig.json"), dotnet.config())
}

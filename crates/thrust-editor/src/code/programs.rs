use super::*;

pub fn programs(root: &Path) -> Result<Vec<Program>> {
    let mut command = Command::new("cargo");
    command
        .current_dir(root)
        .args(["metadata", "--no-deps", "--format-version", "1"]);
    let output = quiet(&mut command)
        .stdin(Stdio::null())
        .output()
        .map_err(Error::wrap("code.cargo", "cargo metadata"))?;
    if !output.status.success() {
        let words = String::from_utf8_lossy(&output.stderr);
        return Err(Error::new(
            "code.cargo",
            words.lines().next().unwrap_or("cargo metadata failed"),
        ));
    }
    let data: Value =
        serde_json::from_slice(&output.stdout).map_err(Error::wrap("code.cargo", "cargo metadata"))?;
    Ok(read_programs(&data))
}

pub fn read_programs(data: &Value) -> Vec<Program> {
    let list = |value: &Value, name: &str| {
        value
            .get(name)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
    };
    let mut found = Vec::new();
    for package in list(data, "packages") {
        for target in list(&package, "targets") {
            let kinds = list(&target, "kind");
            let is = |kind: &str| kinds.iter().any(|known| known == kind);
            if is("bin") || is("example") {
                let source = text(&target, "src_path");
                let features = list(&target, "required-features");
                found.push(Program {
                    package: text(&package, "name").to_owned(),
                    name: text(&target, "name").to_owned(),
                    example: is("example"),
                    features: features
                        .iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect(),
                    source: (!source.is_empty()).then(|| PathBuf::from(source)),
                });
            }
        }
    }
    found.sort_by_key(|program| program.example);
    found
}

use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::{Duration, Instant};

const SETTLED: Duration = Duration::from_secs(3);

pub struct Mirror {
    window: Child,
    since: Instant,
}

fn program(runtime: &Path) -> Option<PathBuf> {
    let support = runtime.parent()?.parent()?;
    let found = support.join("oculus-diagnostics").join("OculusMirror.exe");
    found.is_file().then_some(found)
}

impl Mirror {
    pub fn open([width, height]: [u32; 2]) -> Option<Self> {
        let program = program(&thrust_platform::headset_runtime()?)?;
        let mut command = Command::new(program);
        command.args(["--Size", &width.to_string(), &height.to_string()]);
        command.args(["--SymmetricFOV", "--RightEyeOnly"]);
        Some(Self {
            window: command.spawn().ok()?,
            since: Instant::now(),
        })
    }

    pub fn is_closed(&mut self) -> bool {
        self.since.elapsed() > SETTLED && matches!(self.window.try_wait(), Ok(Some(_)))
    }
}

impl Drop for Mirror {
    fn drop(&mut self) {
        let _ = self.window.kill();
        let _ = self.window.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_runtime_with_a_mirror_opens_a_window() {
        let folder = std::env::temp_dir().join(format!("thrust-mirror-{}", std::process::id()));
        let (own, tools) = (folder.join("oculus-runtime"), folder.join("oculus-diagnostics"));
        std::fs::create_dir_all(&own).unwrap();
        let runtime = own.join("oculus_openxr_64.json");
        assert_eq!(program(&runtime), None);
        std::fs::create_dir_all(&tools).unwrap();
        std::fs::write(tools.join("OculusMirror.exe"), "").unwrap();
        assert_eq!(program(&runtime), Some(tools.join("OculusMirror.exe")));
        std::fs::remove_dir_all(&folder).unwrap();
    }
}

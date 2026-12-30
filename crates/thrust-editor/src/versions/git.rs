use super::{Deed, Sight};
use crate::builder::quiet;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use thrust_core::{Error, Result};

const MOST: &str = "--max-count=300";
const MOST_LINES: usize = 3000;
pub const MERGING: &str = "versions.merging";
const FORM: &str = "--format=%H%x1f%an%x1f%cd%x1f%s";

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Change {
    pub mark: char,
    pub path: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Version {
    pub hash: String,
    pub person: String,
    pub time: String,
    pub text: String,
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct State {
    pub missing: bool,
    pub here: bool,
    pub named: bool,
    pub branch: String,
    pub branches: Vec<String>,
    pub home: String,
    pub tracked: bool,
    pub ahead: u32,
    pub behind: u32,
    pub changes: Vec<Change>,
    pub versions: Vec<Version>,
}

pub struct Report {
    pub state: Option<State>,
    pub lines: Option<Vec<String>>,
    pub outcome: Result<Option<&'static str>>,
}

pub struct Git {
    root: PathBuf,
}

fn changes_of(text: &str) -> Vec<Change> {
    let mut found = Vec::new();
    let mut parts = text.split('\0');
    while let Some(part) = parts.next() {
        let mut words = part.splitn(2, ' ');
        let (kind, rest) = (words.next(), words.next().unwrap_or_default());
        let skip = match kind {
            Some("1") => 7,
            Some("2") => 8,
            Some("u") => 9,
            Some("?") => 0,
            _ => continue,
        };
        let path = rest.splitn(skip + 1, ' ').nth(skip).unwrap_or_default();
        let letters = rest.get(..2).unwrap_or_default();
        let mark = match kind {
            Some("?") => 'A',
            Some("u") => 'U',
            _ => letters.chars().rev().find(|letter| *letter != '.').unwrap_or('M'),
        };
        if kind == Some("2") {
            parts.next();
        }
        found.push(Change {
            mark,
            path: path.to_owned(),
        });
    }
    found
}

fn head_of(state: &mut State, text: &str) {
    for part in text.split('\0') {
        if let Some(name) = part.strip_prefix("# branch.head ") {
            name.clone_into(&mut state.branch);
        } else if part.starts_with("# branch.upstream ") {
            state.tracked = true;
        } else if let Some(counts) = part.strip_prefix("# branch.ab ") {
            let mut counts = counts.split(' ').map(|count| count[1..].parse().unwrap_or(0));
            state.ahead = counts.next().unwrap_or(0);
            state.behind = counts.next().unwrap_or(0);
        }
    }
}

fn version_of(line: &str) -> Option<Version> {
    let mut parts = line.split('\x1f').map(str::to_owned);
    Some(Version {
        hash: parts.next()?,
        person: parts.next()?,
        time: parts.next()?,
        text: parts.next()?,
    })
}

impl Git {
    pub fn new(root: &Path) -> Self {
        Self {
            root: root.to_owned(),
        }
    }

    fn command(&self, words: &[&str]) -> Command {
        let mut command = Command::new("git");
        command
            .arg("-C")
            .arg(&self.root)
            .args(["--literal-pathspecs", "-c", "core.quotepath=false"])
            .args(words)
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_EDITOR", "true")
            .env("LC_ALL", "C.UTF-8")
            .stdin(Stdio::null());
        quiet(&mut command);
        command
    }

    fn far(&self, words: &[&str]) -> Result<String> {
        let mut command = self.command(words);
        let own = std::env::var_os("GIT_SSH_COMMAND").is_some();
        if !own && self.ask(&["config", "core.sshCommand"]).is_empty() {
            command.env("GIT_SSH_COMMAND", "ssh -oBatchMode=yes");
        }
        self.finish(&mut command)
    }

    fn finish(&self, command: &mut Command) -> Result<String> {
        let output = command.output().map_err(Error::wrap("versions.git", "git"))?;
        if output.status.success() {
            return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
        }
        let text = [output.stderr, output.stdout].map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
        let lines = text.iter().flat_map(|text| text.lines()).map(str::trim);
        let lines: Vec<_> = lines
            .filter(|line| !line.is_empty() && !line.starts_with("hint:"))
            .take(4)
            .collect();
        Err(Error::new("versions.git", lines.join(" ")))
    }

    fn run(&self, words: &[&str]) -> Result<String> {
        self.finish(&mut self.command(words))
    }

    fn ask(&self, words: &[&str]) -> String {
        self.run(words).unwrap_or_default().trim().to_owned()
    }

    pub fn state(&self) -> State {
        let mut state = State::default();
        match self.command(&["rev-parse", "--is-inside-work-tree"]).output() {
            Err(_) => {
                state.missing = true;
                return state;
            }
            Ok(output) if !output.status.success() => return state,
            Ok(_) => state.here = true,
        }
        let status = self
            .run(&[
                "status",
                "--porcelain=v2",
                "--branch",
                "--untracked-files=all",
                "-z",
                "--",
                ".",
            ])
            .unwrap_or_default();
        head_of(&mut state, &status);
        state.changes = changes_of(&status);
        let above = self.run(&["rev-parse", "--show-prefix"]).unwrap_or_default();
        let above = above.trim_end_matches(['\r', '\n']);
        for change in &mut state.changes {
            if let Some(own) = change.path.strip_prefix(above) {
                change.path = own.to_owned();
            }
        }
        state.named =
            !self.ask(&["config", "user.name"]).is_empty() && !self.ask(&["config", "user.email"]).is_empty();
        let branches = self.ask(&["branch", "--format=%(refname:short)"]);
        let real = |name: &&str| !name.starts_with('(') && !name.is_empty();
        state.branches = branches.lines().filter(real).map(str::to_owned).collect();
        state.home = self.ask(&["remote", "get-url", "origin"]);
        let log = self.ask(&["log", MOST, FORM, "--date=format:%Y-%m-%d %H:%M", "--", "."]);
        state.versions = log.lines().filter_map(version_of).collect();
        state
    }

    fn keep(&self, text: &str) -> Result<()> {
        self.run(&["add", "--all", "--", "."])?;
        self.run(&["commit", "--quiet", "-m", text, "--", "."]).map(drop)
    }

    fn is_dirty(&self) -> Result<bool> {
        let status = self.run(&["status", "--porcelain", "--", "."])?;
        Ok(!status.trim().is_empty())
    }

    fn restore(&self, version: &str) -> Result<()> {
        if self.is_dirty()? {
            self.keep(&format!(
                "Before going back to {}",
                version.get(..8).unwrap_or(version)
            ))?;
        }
        let source = format!("--source={version}");
        self.run(&["restore", &source, "--worktree", "--", "."]).map(drop)
    }

    fn is_merging(&self) -> bool {
        self.run(&["rev-parse", "--quiet", "--verify", "MERGE_HEAD"])
            .is_ok()
    }

    fn pull(&self) -> Result<()> {
        if self.is_merging() {
            return Err(Error::new(MERGING, "a merge is not finished"));
        }
        self.far(&["fetch", "--quiet", "origin"])?;
        if let Err(error) = self.run(&["merge", "--quiet", "--no-edit", "@{upstream}"]) {
            if self.is_merging() {
                let _ = self.run(&["merge", "--abort"]);
            }
            return Err(error);
        }
        Ok(())
    }

    fn show(&self, sight: &Sight) -> Vec<String> {
        let text = match sight {
            Sight::Version(hash) => {
                let form = "--format=%s%n%an, %cd%n%b";
                self.run(&["show", form, "--stat=100", "--patch", hash, "--", "."])
            }
            Sight::File(path) => {
                let known = !self.ask(&["ls-files", "--", path]).is_empty();
                if known {
                    self.run(&["diff", "HEAD", "--", path])
                } else {
                    let text = std::fs::read(self.root.join(path)).unwrap_or_default();
                    let is_text = !text.iter().take(8000).any(|byte| *byte == 0);
                    let text = String::from_utf8_lossy(&text);
                    let lines = text.lines().take(MOST_LINES).map(|line| format!("+{line}\n"));
                    Ok(if is_text { lines.collect() } else { path.clone() })
                }
            }
        };
        let text = text.unwrap_or_else(|error| error.message);
        text.lines()
            .take(MOST_LINES)
            .map(|line| line.replace('\t', "    ").chars().take(400).collect())
            .collect()
    }

    fn work(&self, deed: &Deed) -> Result<Option<&'static str>> {
        match deed {
            Deed::Start => {
                let own = !self.ask(&["config", "init.defaultBranch"]).is_empty();
                let words = ["init", "--quiet", "--initial-branch=main"];
                self.run(if own { &words[..2] } else { &words })?;
                Ok(Some("versions.started"))
            }
            Deed::Keep(text) => self.keep(text).map(|()| Some("versions.kept")),
            Deed::Name(name, mail) => {
                self.run(&["config", "user.name", name])?;
                self.run(&["config", "user.email", mail]).map(|_| None)
            }
            Deed::Restore(version) => self.restore(version).map(|()| Some("versions.restored")),
            Deed::Discard(path) => self
                .run(&["restore", "--source=HEAD", "--staged", "--worktree", "--", path])
                .map(|_| None),
            Deed::Branch(name) => {
                self.run(&["check-ref-format", "--branch", name])?;
                self.run(&["switch", "--quiet", "-c", name]).map(|_| None)
            }
            Deed::Go(name) => self.run(&["switch", "--quiet", name]).map(|_| None),
            Deed::Home(address) if address.starts_with('-') || address.starts_with("ext::") => {
                Err(Error::new("versions.git", format!("{address} is not an address")))
            }
            Deed::Home(address) => {
                let known = !self.ask(&["remote", "get-url", "origin"]).is_empty();
                let order = if known { "set-url" } else { "add" };
                self.run(&["remote", order, "origin", address]).map(|_| None)
            }
            Deed::Push => {
                self.far(&["push", "--quiet", "--set-upstream", "origin", "HEAD"])?;
                Ok(Some("versions.pushed"))
            }
            Deed::Pull => self.pull().map(|()| Some("versions.pulled")),
            _ => Ok(None),
        }
    }

    pub fn act(&self, deed: Deed) -> Report {
        if let Deed::Show(sight) = &deed {
            return Report {
                state: None,
                lines: Some(self.show(sight)),
                outcome: Ok(None),
            };
        }
        let outcome = self.work(&deed);
        Report {
            state: Some(self.state()),
            lines: None,
            outcome,
        }
    }
}

#[cfg(test)]
mod tests;

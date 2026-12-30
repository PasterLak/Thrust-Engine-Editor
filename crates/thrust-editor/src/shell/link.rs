#[cfg(unix)]
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, SyncSender, channel, sync_channel};
use thrust_core::{Error, Result};

const PIECE: usize = 16 * 1024;
const WAITING: usize = 64;
#[cfg(unix)]
const LEADER: &str =
    "POSIX::setsid(); ioctl(STDIN, 0x20007461, 0); $SIG{INT} = $SIG{QUIT} = 'DEFAULT'; exec {$ARGV[0]} @ARGV";
#[cfg(unix)]
const AWAKE: &str = "env --default-signal=INT,QUIT true 2>/dev/null \
    && exec env --default-signal=INT,QUIT \"$0\"; exec \"$0\"";

pub struct Link {
    child: Child,
    keys: Sender<Vec<u8>>,
    pub heard: Receiver<Vec<u8>>,
    pub whole: bool,
    #[cfg(unix)]
    main: std::os::fd::OwnedFd,
}

fn listen(mut from: impl Read + Send + 'static, to: SyncSender<Vec<u8>>) {
    std::thread::spawn(move || {
        let mut piece = vec![0; PIECE];
        while let Ok(count) = from.read(&mut piece) {
            if count == 0 || to.send(piece[..count].to_vec()).is_err() {
                break;
            }
        }
    });
}

fn speak(mut to: impl Write + Send + 'static) -> Sender<Vec<u8>> {
    let (keys, typed) = channel::<Vec<u8>>();
    std::thread::spawn(move || {
        while let Ok(bytes) = typed.recv() {
            if to.write_all(&bytes).and_then(|()| to.flush()).is_err() {
                break;
            }
        }
    });
    keys
}

fn failed(error: impl std::fmt::Display) -> Error {
    Error::new("shell.start", error.to_string())
}

#[cfg(unix)]
fn command() -> Command {
    let own = std::env::var_os("SHELL").unwrap_or_else(|| "/bin/sh".into());
    let leader = Path::new("/usr/bin/setsid");
    if cfg!(target_os = "linux") && leader.exists() {
        let mut command = Command::new(leader);
        command.args(["--ctty", "/bin/sh", "-c", AWAKE]).arg(own);
        command
    } else if cfg!(target_os = "macos") {
        let mut command = Command::new("/usr/bin/perl");
        command.args(["-MPOSIX", "-e", LEADER]).arg(own).arg("-l");
        command
    } else {
        Command::new(own)
    }
}

#[cfg(unix)]
impl Link {
    pub fn start(root: &Path, size: [usize; 2]) -> Result<Self> {
        use rustix::fs::{Mode, OFlags};
        use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};

        let main = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY).map_err(failed)?;
        rustix::io::fcntl_setfd(&main, rustix::io::FdFlags::CLOEXEC).map_err(failed)?;
        grantpt(&main).map_err(failed)?;
        unlockpt(&main).map_err(failed)?;
        let name = ptsname(&main, Vec::new()).map_err(failed)?;
        let flags = OFlags::RDWR | OFlags::NOCTTY | OFlags::CLOEXEC;
        let side = File::from(rustix::fs::open(name.as_c_str(), flags, Mode::empty()).map_err(failed)?);
        let copy = |file: &File| file.try_clone().map(Stdio::from).map_err(failed);
        let child = command()
            .current_dir(root)
            .env("TERM", "xterm-256color")
            .env("COLORTERM", "truecolor")
            .stdin(copy(&side)?)
            .stdout(copy(&side)?)
            .stderr(Stdio::from(side))
            .spawn()
            .map_err(failed)?;
        let (to, heard) = sync_channel(WAITING);
        listen(File::from(main.try_clone().map_err(failed)?), to);
        let keys = speak(File::from(main.try_clone().map_err(failed)?));
        let link = Self {
            child,
            keys,
            heard,
            whole: true,
            main,
        };
        link.resize(size);
        Ok(link)
    }

    pub fn resize(&self, [wide, high]: [usize; 2]) {
        let size = rustix::termios::Winsize {
            ws_col: wide.min(1000) as u16,
            ws_row: high.min(1000) as u16,
            ws_xpixel: 0,
            ws_ypixel: 0,
        };
        let _ = rustix::termios::tcsetwinsize(&self.main, size);
    }
}

#[cfg(not(unix))]
impl Link {
    pub fn start(root: &Path, _: [usize; 2]) -> Result<Self> {
        let mut child = Command::new("cmd.exe")
            .args(["/Q", "/K", "chcp 65001 >nul"])
            .current_dir(root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(failed)?;
        let missing = || failed("no pipe");
        let input = child.stdin.take().ok_or_else(missing)?;
        let output = child.stdout.take().ok_or_else(missing)?;
        let errors = child.stderr.take().ok_or_else(missing)?;
        let (to, heard) = sync_channel(WAITING);
        listen(output, to.clone());
        listen(errors, to);
        Ok(Self {
            child,
            keys: speak(input),
            heard,
            whole: false,
        })
    }

    pub fn resize(&self, _: [usize; 2]) {}
}

impl Link {
    pub fn send(&self, bytes: Vec<u8>) {
        let _ = self.keys.send(bytes);
    }

    pub fn is_over(&mut self) -> bool {
        !matches!(self.child.try_wait(), Ok(None))
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

# Building and exporting

How the editor is built, what it downloads and which commands it knows. The overview is in the [README](../README.md).

## Build

You need [Rust](https://rustup.rs), and the engine in a folder next to the editor:

```
git clone https://github.com/PasterLak/Thrust-Engine ThrustEngine
git clone https://github.com/PasterLak/Thrust-Engine-Editor ThrustEditor
cd ThrustEditor
cargo run --release -p thrust-editor
```

`bash tools/release.sh` builds the editor together with the compiled engine (`ready/`, about 40 MB). Then projects without scripts or with only blocks, ThrustScript and Lua open at once and need no build; the editor builds the engine for Rust and C# scripts in the background. Without `ready/` the first start compiles the engine once for all projects into `sdk/`. After that a project with Rust or C# scripts compiles only these. C# scripts also need the .NET SDK 8 or newer.

`tools/package-windows.sh` builds a ready zip for Windows x64 on Linux: `target/windows-package/ThrustEditor-windows-x64.zip`. It brings the engine compiled, so projects without scripts or with only blocks, ThrustScript and Lua open and are exported for Windows at once, without the internet and without Rust. Keep `thrust-editor.exe` next to the folders `ThrustEditor` and `ThrustEngine`. The rest is downloaded into `sdk/tools` when a project needs it, without administrator rights and without changing the system:

| What | When | Download |
| --- | --- | --- |
| Rust and a C++ compiler | the first project with Rust or C#, or the first export for Linux or with an own icon, if there is no Rust 1.90 or newer with a working linker | about 300 MB |
| .NET SDK | the first project with a C# script, if there is none | 304 MB |

On Linux the engine also needs the ALSA and udev headers:

| System | Command |
| --- | --- |
| Fedora | `sudo dnf install gcc gcc-c++ pkgconf-pkg-config alsa-lib-devel systemd-devel` |
| Ubuntu | `sudo apt install build-essential pkg-config libasound2-dev libudev-dev` |

## Export

The editor holds nothing for export, so it stays small and a new game plays at once. The first export for a system prepares what that system needs in `sdk/export/<system>`. The editor settings show how much room it takes and clean it.

| From | For | First export |
| --- | --- | --- |
| Windows, Linux, macOS | the same system | compiles the engine for release |
| Windows x64 | Linux | also downloads the compiler Zig, 101 MB, and for C# games the .NET runtime of Linux, 37 MB; adds a Rust target with `rustup` |
| Linux x64 | Windows | also downloads a compiler, 84 MB, and for C# games the .NET runtime of Windows, 37 MB; adds a Rust target with `rustup` |

## Commands

| Command | What |
| --- | --- |
| `cargo run --release -p thrust-editor -- <dir>` | open a project |
| `thrust-editor --export linux <dir>` | export a game without opening a window; also `windows` and `macos` |
| `thrust-editor --check <dir>` | run the checks of a project and read its scripts, minds and rules, ends with an error if there are mistakes |
| `thrust-editor --ask <dir> "gate(X), not can_reach(X)"` | ask a project a question, with the reason; also `--facts` and `--show` |
| `thrust-editor --try <dir>` | play the game at random without a window and tell the mistakes found |
| `thrust-editor --mcp <dir>` | the same as tools for AI agents |
| `thrust-editor --agents <dir>` | let AI agents in an older project use these tools by themselves |
| `tools/release.sh` | build the editor and its ready engine |
| `tools/check.sh`, `tools/test.sh` | checks and tests, GitHub runs them too |
| `tools/pin-engine.sh` | name the commit of the engine this version belongs to, in `engine.commit` |

`sdk/` is renewed when the game crates of this repository change, or with `thrust-editor --prepare`.

## Templates

| Starting scene | What is in it |
| --- | --- |
| Empty 3D, Empty 2D, Empty VR | a camera, with ground or two hands where they fit |
| First person | a player who walks, looks and jumps, a few blocks |
| Side view | 2D: a figure that runs and jumps on two platforms |
| VR with a player | walking, turning in steps, hands that take and throw two cubes; also works in a window |

| Example game | What is in it |
| --- | --- |
| Third person | a robot moved by a script of the project, stairs, crates, a lift, a turnstile |
| Lantern Isle | a whole game made only in the editor: title, two levels, robots, a pause menu, win and lose; scripts in Lua and of blocks |
| 2D platformer | tiles, coins, a lift; blocks and Lua together |

## State

The editor is young. It is developed on Windows and was tested on Fedora 44 with Wayland, X11 and an AMD GPU. Windows programs exported from Linux are built but were not started on Windows yet. On macOS 26 all stored scenarios pass on an Intel Mac, Apple chips are untested. Files can be dropped on the window on Windows and macOS. What is missing is listed in the [plans](../specs/50-roadmap.md).

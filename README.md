<div align="center">

# Thrust Editor

**Make 3D and 2D games for [ThrustEngine](https://github.com/PasterLak/Thrust-Engine) in a fast editor that is written on the engine itself.**

Blocks, Rust and C# · live code · a timeline that goes back · export without a trace of the editor

[Start](#start) · [What it does](#what-it-does) · [Manual](docs/manual.md) · [Plans](specs/50-roadmap.md) · [License](LICENSE)

![A third person game running in the editor](docs/pictures/third-person.jpg)

</div>

## What it does

- **Play in the scene.** Press F5, change values while the game runs, drag the timeline back and go on from there.
- **Live code.** Save a script and the running game takes it without a restart.
- **Three ways to script.** Blocks as in Scratch, Rust, and C#. They work together in one project.
- **3D and 2D.** Physics, materials, lights, weather and an animated person on one side; sprites, tile maps, text and buttons on the other.
- **Files that stay connected.** Rename or move anything with a right click, scenes and materials follow.
- **A game that crashes does not take the editor along.** The game runs in its own process.
- **Opens games written purely in code** too: build, run, tests, output.
- **Costs shipped games nothing.** Exported programs hold no editor code.

## A look around

| | |
| --- | --- |
| ![Blocks](docs/pictures/blocks.jpg) | ![Files](docs/pictures/files.jpg) |
| **Blocks.** One program as blocks, as nodes or as code | **Files.** Folders, drag and drop, right click everywhere |
| ![Platformer](docs/pictures/platformer.jpg) | ![Start screen](docs/pictures/start.jpg) |
| **2D.** Tile maps, sprites and buttons | **Templates.** Seven starting points for a new game |

## Start

You need [Rust](https://rustup.rs), and the engine in a folder next to the editor:

```
git clone https://github.com/PasterLak/Thrust-Engine ThrustEngine
git clone https://github.com/PasterLak/Thrust-Engine-Editor ThrustEditor
cd ThrustEditor
cargo run --release -p thrust-editor
```

The first start compiles the engine once for all projects into `sdk/`. After that a new project compiles only its own scripts. C# scripts also need the .NET SDK 8 or newer.

| Command | What |
| --- | --- |
| `cargo run --release -p thrust-editor -- <dir>` | open a project |
| `tools/release.sh` | build the editor and its ready engine |
| `tools/check.sh`, `tools/test.sh` | checks and tests |

`sdk/` is renewed when the game crates of this repository change, or with `thrust-editor --prepare`.

## Templates

| Template | What is in it |
| --- | --- |
| Third person | a person with live animation and physics, stairs, crates, a lift, a turnstile |
| First blocks | 2D, made only of blocks |
| 2D platformer | tiles, coins, a lift; blocks and Rust together |
| First person playground | grab and throw, materials, doors, two scenes |
| Small game, Small game in C# | the same game in Rust and in C# |
| Empty project | ground and a camera |

## State

The editor is young and is developed and tested on Windows. Export makes Windows programs so far; other systems are planned. What is missing is listed in the [plans](specs/50-roadmap.md).

<div align="center">

# Thrust Editor

**A fast editor for 3D and 2D games on [ThrustEngine](https://github.com/PasterLak/Thrust-Engine).**

[Start](#start) · [Manual](docs/manual.md) · [Building and exporting](docs/building.md) · [Plans](specs/50-roadmap.md)

![A third person game running in the editor](docs/pictures/third-person.jpg)

</div>

- **Change the game while it runs.** Save a script and it is live a moment later. Drag the timeline back and go on from there.
- **Script the way you like.** Blocks, ThrustScript, Lua, Rust and C#, together in one project.
- **Characters and puzzles in a few lines.** Rules say what follows from what, minds say what a character does next.
- **Mistakes found early.** The editor checks the project as you build it, and can play the game by itself until something breaks.
- **Finished games carry no editor.** Export for Windows, Linux and macOS.

## See it

| | |
| --- | --- |
| ![ThrustScript beside the scene](docs/pictures/readme/thrust_script.jpg) | ![A program made of blocks](docs/pictures/readme/blocks.jpg) |
| **ThrustScript.** Easy to read, and mistakes say what to write instead | **Blocks.** Also shown as nodes or as code |
| ![What a villager does next, as a tree](docs/pictures/readme/mind-tree.jpg) | ![A brick wall made of shader nodes](docs/pictures/readme/shader_nodes.jpg) |
| **Minds.** Watch what a character decides, as text or as a tree | **Shader nodes.** Every step shows its picture |
| ![Painting a landscape](docs/pictures/readme/meadow.jpg) | ![Lantern Isle, a whole example game](docs/pictures/readme/isle.jpg) |
| **Landscapes.** Hills, grass and trees with brushes | **Lantern Isle.** A whole example game to look into |

## A script

```
coins = 0

when touch("Coin") {
    coins += 1
    say("Coins: {coins}")
    other.remove()
}
```

## Also inside

Physics, animation, particles, tile maps, traced light, menus, VR, prefabs, sound and film, Git versions, and tools for AI agents. The interface speaks English, German and Russian. The [manual](docs/manual.md) shows all of it.

## Start

You need [Rust](https://rustup.rs) and the engine in a folder beside the editor:

```
git clone https://github.com/PasterLak/Thrust-Engine ThrustEngine
git clone https://github.com/PasterLak/Thrust-Engine-Editor ThrustEditor
cd ThrustEditor
cargo run --release -p thrust-editor
```

On Linux the engine also needs [a few packages](docs/building.md#build).

The editor is young: developed on Windows, tested on Fedora and on an Intel Mac. [License](LICENSE)

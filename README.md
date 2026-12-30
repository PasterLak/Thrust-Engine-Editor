<div align="center">

# Thrust Editor

**Make 3D and 2D games for [ThrustEngine](https://github.com/PasterLak/Thrust-Engine) in a fast editor that is written on the engine itself.**

Blocks, ThrustScript, Lua, Rust and C# · live code · a timeline that goes back · export without a trace of the editor

[Start](#start) · [What it does](#what-it-does) · [Manual](docs/manual.md) · [Plans](specs/50-roadmap.md) · [License](LICENSE)

![A third person game running in the editor](docs/pictures/third-person.jpg)

</div>

## What it does

- **Play in the scene.** Press F5, change values while the game runs, drag the timeline back and go on from there.
- **Live code.** Save a script and the running game takes it without a restart.
- **Five ways to script.** Blocks as in Scratch, whose shapes show what fits where, with own blocks and named inputs, new blocks written in Lua and kept as files, Lua, Rust, and C#. ThrustScript is made for beginners. They work together in one project, and blocks, nodes and Lua turn into each other.
- **Rules.** Say "whoever has the key that fits may open the door" once; blocks, nodes, Lua, Rust and C# ask for what follows, and *why* tells the reason. Two example games, **Castle of Facts** and the murder mystery **The Vane Case**, are decided by rules alone and [show what they are good at](docs/manual.md#games-made-of-rules).
- **Checks.** The same rules watch over the project while you build: a key behind its own door, a name in a script that no thing has, a missing or unused file. A click shows the thing and the reason, nothing has to be started.
- **Tools for AI agents.** An agent asks the project instead of reading its files: who uses this picture, which gate cannot be reached and why, what is in the scene. From the command line or over MCP, read only. New projects tell agents to use them by themselves.
- **Promises and random play.** `function hurt(power) needs power > 0`, `health = 10 in 0 to 100`, `never open(D), not key_of(D).`: the editor tells where the game breaks its word, and [plays it by itself with random keys](docs/manual.md#playing-at-random) until it does. An exported game contains none of these checks.
- **Graphs.** Roads, food webs, family trees: every relation of the rules is a graph, and every language asks it for the cheapest way or for what can be reached. When a bridge falls, the way changes [by itself](docs/manual.md#graphs).
- **Minds.** What a character does next, in a few readable lines: conditions that interrupt, wishes that compete, deeds done by the engine or by a script in any language. The line a character is at lights up while the game runs, a misspelt deed is marked at once, and functions that a mind calls stand out in every script. Values, facts and messages that go from one language to another show where they begin and [who else uses them](docs/manual.md#words-from-other-languages). Links keep one value equal to a formula of others. The example game **The Quiet Thief** is [made of minds alone](docs/manual.md#a-game-made-of-minds). In **The Living Valley** rabbits, foxes and people live, trade and evolve, and [rules, minds and scripts each do what they are best at](docs/manual.md#a-game-made-of-everything).
- **Minds as a tree, rules as cards.** The same file as text or as a picture, one click apart. Change, add and move nodes and conditions with the usual suggestions; notes and layout of the text stay, and the branch a character is at [glows while the game runs](docs/manual.md#minds-and-rules-as-pictures).
- **Maps by sample.** Draw a small tile map and get new ones of any size that look like it.
- **ThrustScript.** A small language of its own: `when touch("Player") { coins += 1 }`. No types, no semicolons, one `=`, and mistakes that say what to write instead. `extends Joint` builds a script on a ready component. `for fox in all("Fox") where fox.hungry` picks from a list, `private` keeps a value to its script. Records hold texts, numbers and lists, and heavy work goes into a function in Rust or C# that is called like an own one: `Tools.mix(1, 2)`.
- **Talks, lessons and scenes.** `tell("Walk to the door", until: ...)` and `talk { "You lied." if known(lies(me)) { } }` bring their own window, and rules decide which answers there are.
- **Lua and ThrustScript without a build.** Save the file, and a quarter of a second later the running game does something else.
- **Keys you know from Blender.** `G X 2`, `R Z 45`, `Shift+D`, middle button to look around. F1 shows them all.
- **Rendered pictures.** One button makes a picture of the scene by tracing its light, as in Blender, up to 8K.
- **VR.** Play the scene in a headset from the editor, or look through six simulated ones without wearing any. Hands, grabbing and throwing are in the template.
- **3D and 2D.** Physics, materials, lights, weather from clear winter days to northern lights, smoke with volume and an animated person on one side; sprites, tile maps with layers, maps from Tiled, lamps, endless backgrounds and text on the other.
- **Yours to look at.** English, German or Russian, blocks in English or German, eight themes, eight accent colors, any size from 75% to 250%.
- **Games without code.** "When it is touched, then open the door" is a line you drag from one thing to the other.
- **Shaders out of nodes.** Patterns, math, colors and bumps are joined like in Blender, with a picture on every node and a turning preview of the result. The editor writes the code.
- **Shaders at hand.** Written in the editor, seen in less than a second, with a slider in the material for each value.
- **Pictures as you need them.** Filter, size and mipmaps for each picture; small ones join in one sheet by themselves, so a whole 2D level is drawn in one step.
- **A whole game to look into.** Lantern Isle has a title, two levels, a win and a loss, and Lua scripts and blocks that share their values.
- **An editor for interfaces.** Drag buttons and texts over the real picture of the game, pull handles, catch on neighbours, and see it on a phone or a wide screen.
- **Every piece a game interface needs.** Switches, tabs, dropdown lists, rings, hearts, bags with dragged items, lists made from data, hints and notices. All are set up by mouse, without code.
- **Nodes as in Blender.** Move, box select, cut, reroute and frame them; wires stay where you put them.
- **A sky out of a photograph.** Drop an `.hdr` file and it lights the scene. Soft shadows, light shafts, darker corners, motion blur, mirrors and the colors of the picture are numbers of the world.
- **A world without a sky.** One color all around, one light and soft haze for puzzles and toy worlds, and outlines around whatever the player looks at.
- **Screens.** Drop a film on the window and it plays on a screen in the scene with its sound, or let a screen show live what another camera sees.
- **Large worlds.** Tens of thousands of blades of grass, stones or leaves from one file, decals, rooms behind windows and materials that know what they are: leaves, water, cloth, glass.
- **Cloth, bones, sound and photos from scripts.** Flags and curtains hang and blow as real cloth, bodies float, a Rust script can set every bone of a model, make sound sample by sample, save noise-free photos of the game and record films with sound and the blur of a real shutter.
- **Scanned places.** Drop a Gaussian splat file (`.ply`, `.splat`) and stand in a place made from photographs, together with ordinary things.
- **Shapes of their own to bump into.** What is seen and what stops others are separate parts; drag the sides of the shape in the scene.
- **Keeps the speed.** When the graphics card is too slow the scene is drawn with fewer pixels, and the interface stays sharp.
- **See what the picture is made of.** Depth, normals, roughness, light only, shadows, reflections: one button in the scene.
- **Your own order.** Rename, move and nest every folder of a project, also `scripts` and `assets`. Scenes, scripts and exported games follow.
- **The code behind a name.** Right click a function or a Datalog fact in a script: its code or its rules open right there.
- **A terminal inside.** A real shell in the folder of the project, with colors, several tabs and full-screen programs. Ctrl and a click on a file name opens the file.
- **Search everything.** Ctrl+Shift+F finds a word in scripts, blocks, shaders and scenes, and replaces it in code. After a new name for a thing it says which scripts still use the old one.
- **Point at things.** A field of a part, a script or a block can mean one certain thing of the scene: pick it in the list or in the picture. Renaming and copying keep it right.
- **Colors your way.** Square or wheel, eyedropper, palettes and harmonies, numbers as 0–255, 0–1, HSV or hex.
- **A drawer you can sort.** Folders in colors, prefabs with a picture of what is inside, filters, cards or a list.
- **Room on your disk.** The settings show what the build files take, and clean them with a button.
- **Versions built in.** Save a version, see what changed, go back, make branches, send them to a server. Git does the work.
- **Your work is safe.** Nothing is written over a file that changed outside, and a frozen game can be started again.
- **Menus without code.** Buttons, sliders, bars, text fields and a ready pause menu, by mouse, keys or gamepad. Lists, grids and edges fit them to every screen.
- **Every value explains itself.** Rest the pointer on a property or a setting: what it does, its unit, what is usual, what 0 means. Comments in scripts become hints too.
- **A list you can read.** Fifteen equal crates take one row, groups are folders, every kind has its color.
- **Animation without code.** Drag the time, move the thing: a door, a lift or a platform is done.
- **Characters that walk.** A model with a skeleton stands, walks and runs by its own speed, with a smooth mix between them, and waves on the way.
- **Code that helps.** Rust scripts get checked hints, the values of a function, and a jump to where a name comes from.
- **Animate anything.** Press the diamond beside a color, a number, a switch or the hour of the day. Keys have curves, ready ones or drawn by hand, and can send messages to blocks and scripts.
- **See what is slow.** A graph of every step; click a peak and the game goes back to that moment.
- **Saved games.** The pause menu saves and loads the whole game, without a script.
- **Landscapes.** Raise hills, paint earth, sand and snow, scatter trees with a brush. Grass grows by itself.
- **They find their way.** Characters follow, stroll and walk around walls without a line of code.
- **Fire, smoke, fountains.** Particles on the GPU, seen while you change them.
- **Prefabs that are scenes.** Open one alone, put prefabs into prefabs, change one and all copies in all scenes follow. In the main scene each is one row.
- **Names that stay connected.** Rename a file, a script or a thing, and scenes, materials, code and rules follow; `F2` in the code does the same the other way round.
- **Texts that know what they name.** Between the quotes of `hear("")`, `pressed("")` or `load_scene("")` the editor offers what the game really has.
- **Mods.** Players add rules and minds to a finished game as plain text files, in a folder `mods` or at any path you name.
- **A game that crashes does not take the editor along.** The game runs in its own process.
- **Opens games written purely in code** too: build, run, tests, output.
- **Costs shipped games nothing.** Exported programs hold no editor code.

## A look around

| | |
| --- | --- |
| ![Blocks](docs/pictures/blocks.jpg) | ![Files](docs/pictures/files.jpg) |
| **Blocks.** One program as blocks, as nodes or as code | **Files.** Folders, drag and drop, right click everywhere |
| ![Platformer](docs/pictures/platformer.jpg) | ![A new project](docs/pictures/start.jpg) |
| **2D.** Tile maps, sprites and buttons | **A new project.** 3D, 2D or VR, from a small starting scene or an example game |
| ![Moving a thing along an axis](docs/pictures/move.jpg) | ![The list of keys](docs/pictures/keys.jpg) |
| **Keys of Blender.** Move, turn and scale with letters and numbers | **F1.** All keys at a glance |
| ![The animation window](docs/pictures/animation.jpg) | ![A linked prefab](docs/pictures/prefab.jpg) |
| **Animation.** Keys on a time line, seen at once in the scene | **Prefabs.** Each opens alone like a scene, saving renews all copies |
| ![A pause menu in a game](docs/pictures/interface.jpg) | ![Robots and a bonfire](docs/pictures/characters.jpg) |
| **Menus.** One click adds a pause menu that works | **Characters and particles.** Robots with own moves, a fire with smoke |
| ![Painting a landscape](docs/pictures/meadow.jpg) | ![A person walking on the stairs](docs/pictures/third-person.jpg) |
| **Landscapes.** Hills, coats, grass and trees with brushes | **A person.** The controller climbs stairs, a script of the project decides the rest |
| ![A Lua script changes the running game](docs/pictures/lua.jpg) | ![A lamp in the evening with traced light](docs/pictures/light.jpg) |
| **Lua.** The game runs on while its script is replaced | **Light.** Rays traced in the editor view |
| ![Lantern Isle running in the editor](docs/pictures/isle.jpg) | ![A text of the game is placed by hand](docs/pictures/pieces.jpg) |
| **Lantern Isle.** A whole game, made only here, as a template | **Interface.** Texts and buttons are dragged where they belong |
| ![An interface is built over the game](docs/pictures/board.jpg) | ![Saved versions of a project](docs/pictures/versions.jpg) |
| **Interface editor.** Drag, resize, line up, try other screens | **Versions.** Kept by Git, seen and brought back in the editor |
| ![A platformer at night with lamps](docs/pictures/night.jpg) | ![The import settings of a picture](docs/pictures/import.jpg) |
| **Light in 2D.** Lamps, a dark world and clouds without an end | **Import settings.** Filter, size and sheets for each picture |
| ![A lava shader beside its picture](docs/pictures/shaders.jpg) | ![Ground painted with the smart brush](docs/pictures/tiles.jpg) |
| **Shaders.** Code, mistakes and values beside the picture | **Smart brush.** Edges and corners of the ground find themselves |
| ![A room without baked light](docs/pictures/unbaked.jpg) | ![The same room with baked light](docs/pictures/baked.jpg) |
| **Before.** A room with the ordinary light | **Baked light.** The same room four seconds later, no card with rays needed |
| ![The page for rendering a picture](docs/pictures/render-page.jpg) | ![A scene as a rendered picture](docs/pictures/render.jpg) |
| **Render.** Size, quality and camera of a picture | **The result.** Every ray traced, for covers, posters and wallpapers |
| ![Things tied together without code](docs/pictures/signals.jpg) | ![The keys of a game](docs/pictures/controls.jpg) |
| **When… then….** Drag a line from a button to a door, without code | **Controls.** Own actions, and keys the player can change |
| ![A menu and a grid that place themselves](docs/pictures/lists.jpg) | ![A light with keys for its color](docs/pictures/glow.jpg) |
| **Rows, grids and edges.** One look for a whole menu, on every screen | **Keys for any value.** A diamond beside each number, color and switch |
| ![The editor in the light theme](docs/pictures/themes.jpg) | ![The editor settings](docs/pictures/look.jpg) |
| **Themes.** Eight themes, from midnight to paper | **Your size.** Eight accent colors, an interface from 75% to 250% |
| ![A car jumps from a ramp](docs/pictures/car.jpg) | ![A map with layers](docs/pictures/layers.jpg) |
| **Cars.** Springs, grip, steering and a camera that follows, in 3D and 2D | **Tile maps.** Layers, smart edges, maps from Tiled |
| ![Things on ropes, springs and hinges](docs/pictures/joints.jpg) | ![Your projects as cards](docs/pictures/projects.jpg) |
| **Joints.** Hinges, rails, springs, ropes and chains, with motors and limits | **Projects.** How each one looked last, its kind and languages |
| ![A block script as nodes](docs/pictures/nodes.jpg) | ![The color picker](docs/pictures/colors.jpg) |
| **Blocks as nodes.** Moved freely, the links hold | **Colors.** Wheel, sliders, 0–255, hex and a dropper |
| ![The surface directions of a scene](docs/pictures/buffers.jpg) | ![The export window](docs/pictures/export.jpg) |
| **Buffers.** Depth, directions, roughness and more, drawn over the scene | **Export.** Platforms, name and size in one window |
| ![A brick wall made of shader nodes](docs/pictures/shader_nodes.jpg) | ![A Lua script as blocks](docs/pictures/convert.jpg) |
| **Shader nodes.** Every step shows its picture, the code writes itself | **Blocks, nodes, Lua.** One script turns into the other and back |
| ![A shell in the folder of the project](docs/pictures/shell.jpg) | ![A script field points at a thing](docs/pictures/references.jpg) |
| **Terminal.** A real shell in the folder of the project | **References.** A field points at one certain thing |
| ![The page for headsets](docs/pictures/headset.jpg) | ![What both eyes see](docs/pictures/headset-eyes.jpg) |
| **Headset.** Start the game in it, or measure it for six models | **Both eyes.** A VR scene as a Quest 3 would show it |
| ![A mistake in ThrustScript with a hint](docs/pictures/thrust_script.jpg) | ![Rules beside the scene](docs/pictures/rules.jpg) |
| **ThrustScript.** Every mistake names its line and what is meant | **Rules.** What follows from what, asked by every language |
| ![A cloak behind the gate it opens](docs/pictures/checks.jpg) | ![What a villager does next, as a tree](docs/pictures/mind-tree.jpg) |
| **Checks.** Rules find a level that cannot be won, before anybody plays it | **Minds as a tree.** The branch in green is what Emil does right now |
| ![The rules of a valley as cards](docs/pictures/rule-cards.jpg) | ![A forest without a sky](docs/pictures/studio.jpg) |
| **Rules as cards.** What follows on top, its conditions below | **A world without a sky.** One color, one light, and outlines around things |

## Start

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
| `tools/check.sh`, `tools/test.sh` | checks and tests |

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

The editor is young. It is developed on Windows and was tested on Fedora 44 with Wayland, X11 and an AMD GPU. Windows programs exported from Linux are built but were not started on Windows yet. On macOS 26 all stored scenarios pass on an Intel Mac, Apple chips are untested. Files can be dropped on the window on Windows and macOS. What is missing is listed in the [plans](specs/50-roadmap.md).

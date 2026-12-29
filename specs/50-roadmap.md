# Roadmap

## Works, checked by driving the program

See the reports of `tools/drive.sh`. The list in `docs/manual.md` holds only what was run. `tools/ui-test.sh` runs the stored scenarios in `tests/drive`, several at once. `crates/thrust-same` runs every block both compiled and interpreted and compares the world after each step.

## Not there yet

| What | Why, and what it needs |
| --- | --- |
| Checks on a server for Linux, Windows and macOS | No workflow yet. It needs the engine beside the editor at a fixed commit and a software renderer |
| Migrations of old projects | `thrust.json` holds `format`, and newer formats are refused. There is no second format yet. `code/` is written once and not renewed when the glue changes |
| Saved games through `thrust_platform::Saves` | `thrust-stage/src/saves.rs` keeps the file before the last one, but has no upgrade of old versions |
| One measure for the size of text | `size_of_words` in `thrust-play/src/layout.rs` is an estimate, so frames do not fit wide words exactly |
| One table of what the editor knows about a part | Limits, icons, words and hints lie in four files. A test names a part without a hint |
| Notices of the system for changed files | `watch.rs` walks the folders, and rests longer the longer a walk takes |
| Versions: solving conflicts inside the editor, comparing scenes as pictures | `versions/git.rs` gives a merge up when both sides changed the same place |
| Export without Rust for another system or with an own icon | `ready/` has only a player for Windows. A player for Linux must be linked against an old glibc, an icon must be written into the resources of the finished program |
| Start templates without a build | Only `lua`, `blocks` and `empty` have no Rust or C# |
| Shader compiler for traced light | It is not downloaded. Without `tools/setup-sdk.sh` the view stays with OpenGL |
| Traced light in exported games: Linux, several flags | `light.pack` is made by starting the game itself with `--pack-light`, so a game for Linux built on Windows has none. The pack is compiled for all material flags; an engine that lists the flags of a project would make faster shaders |
| Animation: several animations per thing, `Track` in C# | `Track` moves places, any numbers and the world, `thrust-play/src/track.rs` |
| Characters: sounds at steps, feet on slopes, things held in a hand | `Actor` plays one move and one on top of it, `thrust-stage/src/picture/cast.rs`. `thrust-animation` has masks, cues and limbs |
| Pictures inside GLB files, plain colors of glTF materials | `MaterialSource` in `thrust-asset` has neither; an import could write the pictures out |
| Large worlds: a scatter that is painted in the editor, pieces with bodies and in baked light | `.scatter` files are written outside, `thrust-stage/src/picture/strew.rs` only shows them |
| Large worlds: textures that arrive one by one | Both renderers know only the textures of `SceneDesc::materials`, so `picture/stock.rs` loads the scene again when files arrive, with growing pauses. The engine needs a call that adds a texture to a loaded scene |
| Rooms, light profiles, height maps, the snow material in OpenGL | `thrust-raster` does not read them from `SceneDesc` |
| Joints: limits of a ball joint, ropes that touch things | `thrust-stage/src/physics/joints.rs`; ropes are one distance and only drawn as a curve, `thrust-stage/src/strands.rs`. `thrust-physics` has ropes, but for its own world of bodies |
| Interfaces: half a line while scrolling, blocks that ask `touching mouse?` of a piece in a list | `thrust-play/src/layout.rs` shows whole lines; `under_mouse` in `blocks/sense.rs` does not know the layout |
| Controls: how far a stick or trigger is pushed | Actions are pressed or not, `thrust-play/src/binds.rs`; `Controls` has 32 bits |
| When… then…: connections that follow a renamed thing, own conditions | They keep names, `thrust-play/src/signals.rs` |
| Cars: gears and sound of the motor, tyre marks and smoke, getting in and out, wheels that push at walls from the side | `thrust-stage/src/physics/wheels.rs` feels the ground with five rays a wheel |
| Layouts and lists inside games, a picture and a date for each saved game | `thrust-stage/src/widgets.rs`; each piece is placed by hand |
| Speed: the time of each script, memory of textures and models | `thrust-stage/src/laps.rs` measures the parts of a step; the engine's `Schedule` tells no times of single systems |
| Saved games: written while the game runs on, `Entity` numbers inside own parts, what physics and animated people remember between steps | `thrust-stage/src/saves.rs` writes all parts as JSON in one step |
| Blocks: text and yes/no as inputs of own blocks | inputs are numbers kept in the frame of the call, `thrust-play/src/blocks.rs` |
| Particles that come back when the time is turned back; in 2D, sparks that stay behind a moving thing | `Sparks` has no state, its picture follows from the time alone, so it rewinds for free |
| Steps that follow the ground and falls as a ragdoll for any model | `CharacterController` moves any thing; `thrust-character` of the engine only knows its own mannequin |
| Ways: the walkable ground shown in the scene, sizes of walkers, jumps and ladders, a crowd that comes back when the time is turned back | `thrust-stage/src/paths.rs` has one mesh for all walkers |
| Landscape: own textures for the coats, finer and larger grounds with less detail far away, holes, wind in the grass, copies scattered without one thing each | `thrust-stage/src/picture/ground.rs`; the grass is one mesh per patch, so `Motion::Grass` cannot bend single blades |
| Shaders: for sprites, for the whole screen, textures of their own; quick changes with traced light | The engine adds surface shaders to a running OpenGL renderer but has only 32 places and never frees one, so the stage starts a new renderer when they are full. The traced renderer compiles all of them again for each change. Effects for the whole screen exist only in the traced renderer |
| Terminal on Windows with full-screen programs | `thrust-editor/src/shell/link.rs` talks to `cmd` through pipes; a pseudo console needs `unsafe` calls |
| References in the text of a script follow a renamed thing only after a click on Replace | `thrust-editor/src/hunt.rs` |
| Replacing in scenes and prefabs, symbols instead of words | `thrust-editor/src/hunt/seek.rs` finds them but changes only code |
| Shader nodes: pictures of their own, groups of nodes, moving corners | A surface shader of the engine gets no textures and no vertex stage. `thrust-editor/src/shades/kinds.rs` holds the nodes, `code.rs` writes the code |
| Buffers: the real targets of the renderer, shadow maps, the traced renderer | The engine does not hand out its targets. `thrust-stage/src/picture/cover.rs` draws the scene again with covering shaders instead, so custom vertex motion stays but the numbers are those of the cover |
| Rendered films of cut scenes, particles in rendered pictures | `Renderer::render_still` makes one picture and leaves particles out |
| Tile maps: polygons, templates, own properties, isometric and hexagonal maps of Tiled, zstd packing, layers that move at their own pace, taking a changed Tiled file over again | `thrust-editor/src/tiled.rs` reads a map once and makes a thing of each layer |
| 2D: steps of a walker that keep to a slope downhill, a flat camera in the engine | `thrust-stage/src/flat` draws by itself, the engine has no orthographic camera |
| Filter, mipmaps and size of one 3D texture | The engine has only `texture_side` and `anisotropy` for all of them. The size of one picture works in exported games, where the file itself is made smaller |
| An icon in Windows programs exported from Linux | `builder/badge.rs` writes a `.res` file, which the mingw linker does not take |
| VR: a run in a real headset, menus in the world, joints of bare hands, ground markers for jumps, Linux | The loop is checked with simulated headsets only. The engine draws no overlay for two eyes and takes OpenGL for headsets only on Windows |
| VR: buttons of Vive, Windows Mixed Reality, Reverb G2, Cosmos, Focus 3, Pico and Varjo controllers | They are ready on the branch `vr` of the engine and work here without a change once it is merged. Until then these controllers depend on the program of the headset to translate them |
| Android export | A host program and an SDK on the machine |
| macOS export from elsewhere, Linux on ARM | macOS needs the SDK of Apple |
| Linux games exported from Windows: on a real desktop with sound and gamepads | Started in Ubuntu 24.04 on a hidden screen with a software renderer |
| Windows programs exported from Linux started on Windows | Built and their imports checked, not run |
| Rules: built out of blocks, a pane with all facts and their reasons, things with the same name told apart, an own reach for `near` | `thrust-play/src/rules/scene.rs`; `why` gives the reason as text |
| Checks: areas for scenes in space and scenes without tiles | `thrust-editor/src/checks` |
| Minds: built out of blocks, the running line shown in the file, a question for a free line of sight, tile maps by sample from the menu and with fixed places | `thrust-play/src/minds`, `thrust-play/src/maps.rs`; `Pattern::grow` already takes fixed cells |
| Lua: things as values and not only names, spawning from nothing, checked hints | `20-languages.md` |
| C#: NativeAOT export, a project file for other editors, debugger | See `20-languages.md` |
| First start of games exported for another system: pictures and models are prepared on the player's machine | The export prepares and packs them by starting the game itself, which works only for the system of this PC. The cooked files do not depend on the system, so a stage of this PC could make the pack for the other one |
| First start of exported games on Windows and macOS | On Linux with Mesa helper threads build the shaders (engine `specs/022-opengl.md`). Elsewhere the driver is asked to do it, which nobody has timed |
| Panes as separate system windows, dropping files on Linux | `thrust-platform` has one window and no event for dropped files; on Windows and macOS the editor listens itself |
| Scene editing for projects written in code | They have no scene file. Possible step: read and change parts of a running game through `thrust-agent` |
| Undo across scenes and prefab files | Each scene has its own history, `thrust-editor/src/links.rs` |
| Occlusion culling, lightmaps finer than a cell | The renderer has only `early_depth`; things behind walls are still sent to the card. The engine bakes probes, without a dark line where things touch |
| Glare around lamps in traced light, spots and panels, choosing lamp shadows | The engine draws glare only for `SceneDesc::lights`; the editor uses `lamps`, which can move without loading the scene again |
| Code editor: renaming a name everywhere, checked hints for C# | `desk/mind.rs` speaks to rust-analyzer; C# needs a server of its own |
| Sounds in the library; moves given to a dropped model by themselves | `library.rs` lists models and textures; `Actor` is added by hand |
| Only the shaders a game needs, shorter first start with traced light | `Renderer` takes a smaller set of `MaterialFlags` only when `SceneDesc::room.materials` is 0, and the stage adds materials while it runs. See [the task for the engine](#task-for-the-engine-fewer-traced-shaders) |
| Triangles and light by lamps in `Sheet` | The stage builds them from masks and cells |
| File dialogs, waking the window from a thread | Missing in `thrust-platform` |

## Task for the engine: fewer traced shaders

The first traced start of a game compiles for about a minute, because the stage has to build the renderer for `MaterialFlags::ALL`.

What stands in the way: `MaterialFlags::needs` in `thrust-scene/src/scene.rs` returns `ALL` as soon as `room.materials` is above 0, and `load_scene` in `thrust-render/src/renderer/population.rs` refuses a scene that needs more than `pipelines.features()`. Materials added later are checked already: `drawable` in `renderer/inhabitants.rs` returns `render.features` for flags the renderer was not built with.

The change:

1. `SceneRoom` gets `flags: Option<MaterialFlags>`, the flags that later materials may use. `None` means all of them, as today, so no caller changes.
2. `MaterialFlags::needs` returns `ALL` only for `room.materials > 0` with `flags: None`. With `Some(flags)` it adds them to what the materials, meshes, ground and pages of the scene need.
3. `Scene::windowed` in `loading.rs` keeps asking `needs`, so a room that allows `WINDOW` stays prepared for windows.

Tests: a renderer built for a few flags loads a scene with room for materials; it takes a new material within these flags; it refuses one outside them with `render.features` and goes on drawing; `None` behaves as before.

Then in this repository: `--pack-light` and `Rays::on_window` get the flags of all materials, models and prefabs of the project instead of `ALL`, `ROOM` passes the same flags, and a material outside them, which only a script can make, is drawn without its special flags and named in the log. Measure the first start with an empty driver cache before and after.

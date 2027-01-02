# Roadmap

## Works, checked by driving the program

See the reports of `tools/drive.sh`. The list in `docs/manual.md` holds only what was run. `tools/ui-test.sh` runs the stored scenarios in `tests/drive`, several at once. `crates/thrust-same` runs every block both compiled and interpreted and compares the world after each step. `crates/thrust-tongues` runs every command in ThrustScript, Lua, C# and Rust and compares the worlds; a new command needs a line in its `given.rs`.

## Not there yet

| What | Why, and what it needs |
| --- | --- |
| Migrations of old projects | `thrust.json` holds `format`, and newer formats are refused. There is no second format yet. `code/` is written once and not renewed when the glue changes |
| Saved games through `thrust_platform::Saves` | `thrust-stage/src/saves.rs` keeps the file before the last one, but has no upgrade of old versions |
| One measure for the size of text | `size_of_words` in `thrust-play/src/layout.rs` is an estimate, so frames do not fit wide words exactly |
| One table of what the editor knows about a part | Limits, icons, words and hints lie in four files. A test names a part without a hint |
| Notices of the system for changed files | `watch.rs` walks the folders, and rests longer the longer a walk takes |
| Versions: solving conflicts inside the editor, comparing scenes as pictures | `versions/git.rs` gives a merge up when both sides changed the same place |
| Export without Rust for another system or with an own icon | `ready/` has only a player for Windows. A player for Linux must be linked against an old glibc, an icon must be written into the resources of the finished program |
| `shake_pad` inside the editor | The game runs as a process of its own there, and the editor holds the gamepad. A started or exported game shakes it, not tried with a real gamepad yet |
| Start templates without a build | Only `lua`, `blocks` and `empty` have no Rust or C# |
| Shader compiler for traced light | It is not downloaded. Without `tools/setup-sdk.sh` the view stays with OpenGL |
| Traced light in exported games: Linux, several flags | `light.pack` is made by starting the game itself with `--pack-light`, so a game for Linux built on Windows has none. |
| Animation: several animations per thing, `Track` in C# | `Track` moves places, any numbers and the world, `thrust-play/src/track.rs` |
| Characters: sounds at steps, feet on slopes, things held in a hand | `Actor` plays one move and one on top of it, `thrust-stage/src/picture/cast.rs`. `thrust-animation` has masks, cues and limbs |
| Large worlds: a scatter that is painted in the editor, pieces with bodies and in baked light | `.scatter` files are written outside, `thrust-stage/src/picture/strew.rs` only shows them |
| Large worlds: textures that arrive one by one | Both renderers know only the textures of `SceneDesc::materials`, so `picture/stock.rs` loads the scene again when files arrive, with growing pauses. The engine needs a call that adds a texture to a loaded scene |
| Rooms, light profiles, height maps, the snow material in OpenGL | `thrust-raster` does not read them from `SceneDesc` |
| Joints: limits of a ball joint, ropes that lie on each other, ropes in 2D that lie on things, a rope that keeps its bends when time is turned back | `thrust-stage/src/physics/joints.rs` and `cords.rs` over `Cordage` of `thrust-physics` |
| Breaking: hollow shapes, models of several materials, pieces that break again, a sound of its own, another material inside | `thrust-stage/src/shards.rs` cuts one closed convex mesh, `breaking.rs` holds the rules |
| Blocks: everything called by one name in turn, vectors | `ONLY_IN_TEXT` in `thrust-play-build/src/blocks/speech.rs` lists what only the text languages can say |
| Interfaces: half a line while scrolling, blocks that ask `touching mouse?` of a piece in a list | `thrust-play/src/layout.rs` shows whole lines; `under_mouse` in `blocks/sense.rs` does not know the layout |
| Speed: the place of a thing inside another one | `Me::matrix` in `thrust-play/src/blocks/sense.rs` looks through all things for each parent; an index like `blocks/names.rs` would end that |
| Controls: how far a trigger is pushed | Actions are pressed or not, `thrust-play/src/binds.rs`; `Controls` has 32 bits |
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
| 2D: steps of a walker that keep to a slope downhill, a flat camera in the engine | `thrust-stage/src/flat` draws by itself. Only the traced renderer of the engine has an orthographic lens, `Lens` in its `renderer/panes.rs` |
| Filter, mipmaps and size of one 3D texture | The engine has only `texture_side` and `anisotropy` for all of them. The size of one picture works in exported games, where the file itself is made smaller |
| An icon in Windows programs exported from Linux | `builder/badge.rs` writes a `.res` file, which the mingw linker does not take |
| VR: ground markers for jumps, Linux, a thorough test in a real headset | One game ran in a Quest over Link, bare hands were not checked there. Traced light in a headset (Vulkan, both eyes) ran only with the stand-in of the engine, not in a real one yet. The engine draws no overlay for two eyes and takes OpenGL for headsets only on Windows |
| macOS export from elsewhere, Linux on ARM | macOS needs the SDK of Apple |
| Linux games exported from Windows: on a real desktop with sound and gamepads | Started in Ubuntu 24.04 on a hidden screen with a software renderer |
| Windows programs exported from Linux started on Windows | Built and their imports checked, not run |
| Rules: built out of blocks, a pane with all facts and their reasons, things with the same name told apart, an own reach for `near` | `thrust-play/src/rules/scene.rs`; `why` gives the reason as text |
| Checks: areas for scenes in space and scenes without tiles | `thrust-editor/src/checks` |
| Minds: built out of blocks, tile maps by sample from the menu and with fixed places | `thrust-play/src/minds`, `thrust-play/src/maps.rs`; `Pattern::grow` already takes fixed cells |
| Rules: `count(X, relation(X))` in a rule; today a script counts and tells a fact, or two things are named with `A != B` | The engine `thrust-rules` has no aggregates |
| Minds: two deeds side by side, answers of a condition used in the deed (`when meal(me, What) { eat(What) }`) | `thrust-play/src/minds`, engine `thrust-minds` |
| Minds and rules as pictures: moving nodes by dragging, reading very large files beside the interface thread (200 KB take 50 to 90 ms in a debug build) | `thrust-editor/src/desk/visual` |
| C#: a method that takes a part with texts and changes the same text through a command that answers at once reads a freed text afterwards | `Words` in `thrust-play-build/src/csharp/rows.rs` points into the world, everything else is a copy |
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
| Triangles and light by lamps in `Sheet` | The stage builds them from masks and cells |
| Shortcuts by the printed letter on Linux and macOS | `thrust-platform` tells a shortcut by the place of the key. On Windows the editor asks the system itself, `thrust-ui/src/drops.rs` |
| Undo for a duplicated or new file | `work/disk/steps.rs` takes back new folders, names, moves and deletions |
| A sharp centre (`foveation`) for houses in a headset, a small copy of an eye for the monitor | The room shaders of the engine have no `foveation.slang`. `Gpu::read` waits until the card is idle and `copy_to_buffer` takes the whole picture, so the stage opens the mirror of Meta instead, `headset/mirror.rs` |
| File dialogs, waking the window from a thread | Missing in `thrust-platform` |
| Android: scripts in Rust, C# and Lua | Only blocks and ThrustScript run there, `thrust-phone` |
| Pictures of light of glTF materials | The engine reads only the factor and leaves it out when the model has a picture for it |
| Crash reports: shown by the game at its next start, a place in the editor to read them | `thrust-stage/src/crashes.rs` only writes them. macOS and Android know panics alone |
| Sound around the head: ways through open doors, walls of several materials, a scene with a moving origin | `thrust-stage/src/sound/hall.rs`. `Space::set_openings` of the engine waits for places and how far they are open |
| Music: songs that change their tempo, more than four layers, hearing a song in the editor without playing | `thrust-stage/src/sound/tune.rs` over `Music` of `thrust-audio` |
| Moves: a picture of the rules as a graph, feet that stay on the ground, moves chosen by the way ahead | `MoveRules` in `thrust-play/src/passages.rs` is a list. `Stance` and `Matcher` of `thrust-animation` are not used |
| Playing together: a server that introduces players over the internet, replays, voices, what is far sent less often, wheels of other players' cars, adding up changes made at the same moment, a second window from the editor, phones (the package does not ask for the network) | `thrust-stage/src/online.rs` over `Host`, `Guest` and `LanBeacon` of `thrust-net`. `Rendezvous`, `Relevance`, `Recorder` and `Microphone` of `thrust-audio` are not used |
| Ropes that lie on things: a slack rope starts as a bow that may begin inside the floor | `Rope::new` of `thrust-physics` lays it without looking at what is around |
| Soft bodies, ground that can be dug | Engine specs 047, 067. The physics of the editor is its own, so their bodies have to be joined with `thrust-stage/src/physics` |
| Water that pours, waves that carry, hair of strands, faces, eyes | Engine specs 049, 030, 051, 079 |
| Effects of a game for the whole screen with traced light | `Renderer::add_effect`, engine `specs/044-screen-effects.md` |
| Split screen | `thrust-render/src/renderer/panes.rs` |
| Games in a browser | `thrust-webgpu`, engine `specs/041-web.md`. Scripts would have to be compiled for it |
| Virtual textures and geometry, tints and blended ground of large worlds | Engine specs 054, 055, 034 |
| Materials that look lit, shadows and trails of particles | `MaterialFlags::LIT`, `SceneDesc::particle_extras` |

# Architecture

## Processes

- **Editor** (`thrust-editor`): interface, document, undo, files, builds.
- **Stage** (`thrust-stage` with the `live` feature): built inside the user's workspace, loads the game as a library, runs it, draws off screen and sends pictures over a loopback socket.
- **Shipped game** (`thrust-stage` without `live`): the same scene loader and renderer with a window.

The editor opens a port and starts the stage with `THRUST_EDITOR` (address) and `THRUST_EDITOR_TOKEN`.
Pictures have two credits: the stage draws the next one only after the editor has taken one, so a slow side never builds a queue.

## Crates

| Crate | Role | In a shipped game |
| --- | --- | --- |
| `thrust-play` | what scripts use: parts, controls, `part!`, `resource!` | yes |
| `thrust-play-build` | finds scripts at build time | build only |
| `thrust-stage` | loads scenes, runs and draws them; `headset.rs` is built with the feature `vr` | yes, without `live`; `vr` only for games that start in a headset |
| `thrust-wire` | messages between editor and stage | no |
| `thrust-ui` (package `thrust-editor-ui`, the engine has a `thrust-ui` too) | places, panels, icons and the OpenGL renderer of the editor on top of the `thrust-ui` of the engine, which gives presses, text fields, glows, calculation, the clipboard and all widgets of `Ui::engine` and `Ui::guest` | no |
| `thrust-editor` | the program | no |

## The ready engine

`thrust-play/src/places.rs` knows where the files of a project are. Nine kinds of files have a home folder each, `scripts`, `assets` and so on, and `places` in `thrust.json` names those that were moved. What a file is, its ending and contents tell, not its folder. Scripts, minds, rules, shaders and materials are known by name; scenes, prefabs and assets by the path from their home, with `../` when they lie outside, so the engine needs no change. `census` reads a project once; the editor and a live stage call it on threads of their own.

`sdk/` (ignored by git) holds a copy of the engine and of the four game crates, one build folder for all projects and one cache of compressed textures. `sdk.rs` copies only files whose bytes differ, so cargo rebuilds only what changed, then builds a hidden empty project for play. Nothing is built for export. `sdk/ready.json` keeps a hash of the game crates; if it differs, the editor prepares again in the background and the start screen shows it.
Changes in `../ThrustEngine` reach projects only with `--prepare` or `tools/release.sh`. Opening a project points its `Cargo.toml` at `sdk/`.
Two projects with the same name share program names in the build folder: do not build them at the same moment.

## Export kits

Projects whose scripts are all Lua or blocks are "loose": the stage gets no library. `loose.rs` of `thrust-stage` (feature `loose`) reads the scripts, `loose/play.rs` runs blocks, `loose/works.rs` names the work of every block. Sums and comparisons are done without a list of given values, and fixed texts are lent, not copied. The Rust printer `blocks/make.rs` and `loose/play.rs` walk the same states of `blocks/states.rs`, so a new block needs its code in `catalog.rs` and its line in `works.rs`; `lua/slots.rs` of `thrust-play` holds 64 blank part types whose names and fields come from the scripts. Look parts up with `find_part` and `part_name`, never by `kind.name`. `ready/` holds a compiled stage for PCs where `sdk/` was never built, and `thrust-ready-game`, the player that exported loose projects get.
`outfit.rs` equips Windows PCs without Rust: pinned downloads of `rustup` and `llvm-mingw` go to `sdk/tools`, the .NET SDK only for projects with C# scripts. `dress` gives these tools to every program the editor starts. `sdk.rs` finds the editor's folder around the program, else where it was compiled.
`kit.rs` knows for which systems this one can export. A kit lives in `sdk/export/<system>`: `build/` is its own cargo folder, `tools/` a downloaded compiler, `kit.json` the digest of the download. The first export installs it on the build thread, so an editor that never exports downloads and compiles nothing for it.
Linux makes Windows programs with the Rust target `x86_64-pc-windows-gnullvm` and a fixed release of llvm-mingw. The archive is checked against a SHA-256 in the source, compilers for other processors are left out, and the C and C++ runtimes are linked statically so that players need no extra libraries.
Windows makes Linux programs with the target `x86_64-unknown-linux-gnu` and a fixed release of Zig, which brings a C and C++ compiler, a linker and the names of glibc 2.28. Cargo and `cc` want one program for each tool, so copies of the editor named `thrust-cc`, `thrust-cxx`, `thrust-ar` and `thrust-link` lie in `tools/bin`; `shim.rs` translates their words for Zig. ALSA is linked against an empty library made from the names in `alsa-sys`; the real one comes from the PC of the player. `builder/bundle.rs` writes the archive.
The .NET runtime beside a C# game is copied from the installed SDK. For another system the same version is downloaded into `dotnet/` of the kit and checked against the SHA-512 in the release list of Microsoft. The scripts themselves are the same for every system.

## Scenes and materials

The document holds one scene and all materials, so undo covers both. Materials are saved to `materials/*.json`, a `Look` names one. When the running game changes scenes, the editor stops sending edits until the game is stopped.

## A shipped game pays nothing

The feature `live` holds the socket, history for rewinding, picking, outlines, reading pictures back and hot reload.
Export builds with `--no-default-features`, so this code is not compiled in, not merely switched off.
Scripts are linked statically and called directly. `tools/check.sh` lints both variants.
What is not used stays out:
- Files in `assets/`: `goods::used` keeps what scenes, materials, prefabs, scripts, shaders, rules or minds name in quotes, and what those files need themselves. A name put together in a script (`"rocks/" .. name`, `"rocks/{n}.png"`, `name .. ".png"`) keeps everything that fits its known part. Licences, credits and lists of sources always stay. The rest is listed in `dist/left-out.txt`. `export.only_used: false` in `thrust.json` takes all files.
- Languages: a compiled game holds only those it has scripts in (`20-languages.md`). The ready player for loose games holds Lua and blocks.
- Traced light and VR are features of the build, shaders are cut to the materials the game shows (`light.pack`). .NET comes without the libraries in `UNUSED` of `dotnet.rs`.

## Threads

The interface thread only draws and exchanges messages. Separate threads: reading and writing the wire, cargo, watching files, saving.
In the stage: asset loaders and the engine's job pool for systems.

Thumbnails are decoded on three threads into one texture of 256 cells; library files are copied on their own thread.

## Physics and sound

`Body` and `Sound` are ordinary parts and hold the whole state: velocity, spin, position in the file. The rapier world and the mixer are rebuilt from them, so rewinding, hot reload and saving need nothing extra.
`Touches` lists the contacts of a step for scripts. Models collide as a hull when free and as exact triangles otherwise.

## Code editor and tools

`desk/` is the built-in code editor: `text.rs` holds the text, caret and undo, `ink.rs` colors it line by line, `tongue.rs` knows the languages, `view.rs` draws it with a monospaced system font. It writes files like any other program would; the watcher then orders a build.
Icons are short shape strings in `thrust-ui/src/icons.rs`; `signs.rs` gives every action, part and tab its icon, so menus and the command list need no icon of their own.
Graphs are sampled in the stage after each step (`probes.rs`, only with `live`) and sent with the reports, so no step is missed at any speed.
Playing from the view moves the player only in the stage; stopping sends the untouched scene again.

## Windows and dragging

`dock.rs` holds the layout: a tree of splits with groups of tabs, and floating groups. It knows nothing of drawing and is tested alone. `panes.rs` draws it and moves tabs. A new window is one more `Pane`.
`carry.rs` is the only drag and drop: a source calls `start` with a `Cargo`, a target calls `accept` with what fits. Whoever accepts first while drawing gets it, so small targets ask before the window around them.

## Speed

A stage without a project is started on the start screen and has its shaders ready when a project is opened. If nothing changed since the last good build (`.thrust/built.json`), the game starts at once and cargo checks beside it.
Changed assets are loaded aside and only those that rest on the changed files; the old picture stays until they are ready.
The list of things and the marks are kept until `Document::edition` changes, and things are found through an index, so a frame does not walk the scene.

## Projects written in code

A folder without `thrust.json` but with `Cargo.toml` opens in code mode. The editor asks `cargo metadata` for programs and examples, then builds, runs, stops and tests them and shows problems and output.
It never writes into the project; settings are kept in the user's `~/.thrust/editor.json`.
The program keeps its own window and renderer. If it uses `thrust-agent`, the editor passes `THRUST_AGENT`, connects, and offers pause and steps.
The scene of such a game is not editable: it exists only in its code.

## Flat scenes

`Show` draws through `picture/painter.rs`: the OpenGL renderer, or with the feature `rays` the Vulkan one in `picture/rays.rs`. Both take the same `SceneDesc`. The Vulkan one is made on a thread of its own while OpenGL draws, then `picture/light.rs` swaps them. A still view keeps drawing for 48 frames so that the noise settles. An exported game with rays (`traced.rs`) prepares them for its window while a bar fills. Its shaders are made only for the `MaterialFlags` that the files of `materials` need: `needs.rs` gathers them at `--pack-light`, `light.pack` carries them, and `SceneDesc::later_flags` tells the engine that later materials stay within them. A material outside them is drawn without its special flags and the game says so once. The editor itself always prepares all flags. `cargo test -p thrust-stage --features rays -- --ignored fewer_shaders` compares the pictures of both. `Rays` then draws at `present`. In a headset `headset/source.rs` opens a session for Vulkan or OpenGL, `headset/light.rs` and `picture/eyes.rs` draw both eyes with traced light, and `headset/between.rs` moves things between two steps of the game. No OpenGL context exists in such a game: `flat/strokes.rs` turns the pieces of the flat layer into strokes and `picture/pen.rs` writes them into the `Sheet` of the engine. `Sheet` has only boxes, circles, pictures and letters, so triangles become two corners of a mask, ovals a stretched mask, and boxes under 2D lamps small cells with a colour each. `cargo test -p thrust-stage --features rays -- --ignored both_ways` draws both ways and compares them. At export `--pack-assets` (`ready.rs`) loads each scene once and keeps the cooked files; `cache/times.txt` holds the times of the assets, because their names depend on them, and the game sets them again after unpacking. `--pack-all` (`ready/pack.rs`) does the same, asks the loader for every model, rig, material and picture of `assets` as well, writes `data/assets.pack` with `AssetStore::export` and lists in `packed.txt` what is whole in it. The editor (`builder/goods.rs`) then removes the listed models with their buffers and the listed pictures that no scene, prefab or script names. `Loader::new` takes the pack when it is there; a store from a pack never looks at loose files, so a coarse level that is missing is made while the game runs.

`Screen` in `thrust-stage` holds two renderers: `Show` (3D, the engine) and `Flat` (sprites, tiles and letters as instanced quads). The resource `Space` decides which one draws a scene. An exported flat game never creates the 3D renderer. In a 3D game `Flat` draws only what is fixed on screen.

The editor looks at a flat scene with an ordinary perspective camera along -Z. For things at z = 0 this is exactly the flat picture, so the gizmo, picking and marks need no second path.

## Playing together

`thrust-play/src/multiplayer.rs` has the parts and the settings, `thrust-stage/src/online.rs` the rest: `online/lines.rs` joins it to `Host` and `Guest` of `thrust-net`, `open.rs` opens sockets, `things.rs` knows which thing is which on every computer, `news.rs` reads letters, `record.rs` packs places.

- `before` runs at the start of a step: it reads the network and lays what others move. `after` runs at its end and tells what has changed here.
- Every thing has one owner, who simulates it. Everywhere else its family has the part `Elsewhere`: scripts, minds, tracks, signals and walkers skip it, physics carries it.
- Numbers: things of the scene keep theirs, others get `seat << 24 | number`. Every scene has an epoch, letters and places of an older one are dropped.
- Places go 20 times a second, from the host in snapshots, from guests as murmurs with their time. Everything else goes as JSON letters that arrive once and in order.
- `Play for two`: `pair.rs` of the editor starts the stage program twice with `--together host` and `--together guest`, the guest when the host says that it is open. `thrust-stage/src/together.rs` tells the state as JSON lines. Sockets stay on the loopback address. With `THRUST_EDITOR_SILENT` both run without windows.
- What comes from outside is checked: owner, listed fields, messages and values, number of things, paths that leave the game's folder.

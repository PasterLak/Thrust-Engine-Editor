# Roadmap

## Works, checked by driving the program

See the reports of `tools/drive.sh`. The list in `docs/manual.md` holds only what was run.

## Not there yet

| What | Why, and what it needs |
| --- | --- |
| Vulkan and ray traced picture | The stage draws with `thrust-gl`. A second backend behind the same `Show` interface |
| Animation parts | The engine crate exists, parts and stage systems do not |
| Joints, compressed sound files | Bodies touch and collide, sounds are 16-bit WAV only |
| Layouts, sliders and text fields inside games, buttons by gamepad | `Press` makes a button of a sprite and a text; each is placed by hand |
| Blocks: own blocks with named and text inputs | `a` and `b` are numbers kept in the frame of the call, `thrust-play/src/blocks.rs` |
| Particles in 3D, sparks that stay behind a moving thing | `Sparks` has no state, its picture follows from the time alone, so it rewinds for free |
| Other bodies and clothes for `Person`, people moved by the game (walk to a point) | The mannequin comes from `thrust-character` |
| 2D: lights, slopes and autotiles, sprites sorted by height, a flat camera in the engine | `thrust-stage/src/flat` draws by itself, the engine has no orthographic camera |
| VR and Android export | Host programs and templates; Android needs an SDK on the machine |
| Linux export from Windows, macOS export from elsewhere | A kit in `kit.rs` with a linker and the ALSA and udev libraries of Linux; macOS needs the SDK of Apple |
| Windows programs exported from Linux started on Windows | Built and their imports checked, not run |
| C# games exported for another system | Needs the .NET runtime of that system as a download |
| Wayland windows in the engine | `glutin` of the engine lacks the feature `wayland`, so OpenGL windows fail there. `thrust-ui` and `thrust-stage` switch it on until the engine does |
| Fonts of Fedora in the engine | `thrust_platform::system_font` does not know the Liberation folder of Fedora. The editor and the flat stage look there themselves |
| Lua | `20-languages.md` |
| C#: NativeAOT export, a project file for other editors, debugger | See `20-languages.md` |
| Shader cache in `thrust-gl` | Starting the renderer takes about 2 s on the test PC. The editor hides it by warming a stage on the start screen, an exported game cannot |
| Panes as separate system windows, dropping files outside Windows | `thrust-platform` has one window and no event for dropped files; on Windows the editor listens itself |
| Scene editing for projects written in code | They have no scene file. Possible step: read and change parts of a running game through `thrust-agent` |
| Linked prefabs | A prefab is copied, later changes to it do not reach the copies |
| Lamps by day: the raster renderer lights them only at night. New or moving lamps without a scene rebuild, lamp shadows, particles | Limits of the raster renderer |
| Go to definition, checked completion in the code editor | It offers words of the file and of the parts. Needs rust-analyzer as a helper program |
| File dialogs, waking the window from a thread | Missing in `thrust-platform` |

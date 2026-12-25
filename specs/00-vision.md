# Vision

An editor for ThrustEngine, written on the engine. One person makes, runs, tests and ships a game in it.

## What we keep from Unity, Godot and Unreal, and what we change

| Usual way | Trouble | Here |
| --- | --- | --- |
| Play mode is a separate world, edits made in it are lost | Tuning is repeated by hand | What you change stays, what the game changes goes. An edit reaches the document and the running game at once |
| The game runs inside the editor process | A crash in a script takes the editor with it | The game is a separate process. It can crash, the editor builds and starts it again |
| Pause and step only | A bug is over before you pause | A time line: go back to any kept step and continue from there |
| Many docked panels and menus | A newcomer searches, an expert travels | One picture, two panels, one palette (Ctrl+K) that holds every command, file and part |
| Separate move, rotate and scale tools | Constant switching | One gizmo with all handles |
| Scripts are registered or attached through settings | Ceremony before the first line | A file in `scripts/` is enough |
| The editor is linked into the game | Extra weight and risk | A shipped game contains no editor code |

## Rules

- The interface never waits for a build, a disk, a socket or a game.
- A shipped game pays nothing for the editor: see `10-architecture.md`.
- A project made without the editor can be opened, run and tested without changing its files.
- State honestly what does not work yet: see `50-roadmap.md`.

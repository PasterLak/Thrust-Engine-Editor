# Script languages

Status: Rust, C#, blocks, Lua and ThrustScript work. The first sections are the original plan; what was built is described below, from "C# as built" on. All languages came without dynamic components in the engine, because the parts of every script become ordinary Rust parts.

## What every language shares

The world is the common ground. Parts and resources are described by `thrust-reflect`, by name, with typed fields and defaults. The inspector, scene files, undo, rewind and reload work with these descriptions and never with a language.
So a part declared in one language is visible to all others.

## Two kinds

- **Built** (Rust, C#; later Zig, C++): compiled ahead into the game library.
- **Run** (Lua; later others): source is loaded by a virtual machine at run time and replaced without a build.

## The boundary

`thrust-play/src/lua/tongues.rs` is the one table of script languages, used by the game, the build and projects without a build. A row is a file ending and a `Way`:

- `Told(Tale)`: the language is translated to Lua. `speak` gives the text with what the script wants, gives and needs, `friendly` rewrites mistakes. ThrustScript is one. Such a language is one file and one row, nothing else changes: `tongues/tiny.rs` is a language of two sentences that only tests know, and it is built, read without a build and run through its row.
- `Rust`, `Sharp`, `Blocks`, `Lua`: ways with their own code in `thrust-play-build`. A language that needs a compiler or a machine of its own gets a new way, and the places that must handle it are found by `Way::`.

A translated line should stay on its line, so that mistakes name the right place. What the language can do in the game are the functions of `lua/prelude.lua`, so a new language has all of them at once.

- An error carries file, line and text and becomes a `Problem` in the editor, exactly like one from cargo.
- A script never keeps a reference to the world between steps. Its own state lives in its part, otherwise rewind and reload would lose it.

## What it needs from the engine

Parts whose type is known only at run time: `thrust-ecs` stores Rust types today. This is the one real engine change (dynamic components with a layout made from a description). It comes before Lua.

## What it needs from the editor

A variant of `Tongue` in `tongue.rs`: title, words to colour, comment sign, how to find the parts declared in a file, and templates of new scripts. The compiler names every place that has to decide something for it, and a test compares it with the table of the game.

## Cost for games

The code of a language enters an exported game only if `scripts/` has files of that language. A game without Lua files contains no virtual machine.

## Order

1. Dynamic components in the engine, measured against Rust ones.
2. The table above. ThrustScript was the first translated language, the small one of the tests the second.
3. C#: done before the others, because it needs no dynamic components, see below.

## C# as built

`thrust-play-build` reads `scripts/*.cs`. For each `[Part]` it writes an ordinary Rust part, so storage, properties, saving, rewinding and hot reload need nothing new. For each `[Run]` it writes a Rust system that copies the wanted columns into plain rows, calls C# once with pointers to them, and writes back only rows that differ. Orders (`Game`) come back as bytes and are applied after the call.

The C# compiler of the installed SDK is called directly (under a second). The assembly is put into the game library, so reloading that library reloads C# too; each build has its own assembly name, old ones stay in memory until the stage ends. The runtime starts at the first call, from `dotnet/` beside an exported game or from the SDK in the editor.

`game.Me(self)` sends most commands without text: `Bridge.Short` asks at once and `Bridge.Brief` keeps an order for later, both with the name, one text and up to four numbers. `blocks/orders.rs` answers them with the same functions as the way through text, which is left for lists, long texts and answers in words. A question costs 0.04 to 0.16 us and an order 0.06 to 0.2 us, three to ten times less than through text.

Scripts are compiled with optimization in the editor too.

`thrust-tongues/tests/cost.rs` (ignored) prints the price of C# commands and of compiled blocks, `loose/tests/cost.rs` of `thrust-stage` the price of interpreted blocks. The first needs a folder `dotnet` beside the test program in a release build.

NativeAOT would remove the runtime from exports. It needs the ILCompiler package from NuGet and a platform linker.

## Lua as built

- Lua 5.4 through `mlua`, compiled from source with the C compiler the engine needs anyway.
- `thrust-play-build/src/lua.rs` runs the head of each script while the game is built and reads `part { }` and `shared { }`. The part becomes a Rust part with a `Memory`, shared values become fields of `Everyone`, together with those of blocks.
- `thrust-play/src/lua.rs` runs the scripts: one virtual machine for the game, one system for each script. Values of a thing are put into the table `self` before the calls and taken back after them, so nothing lives in the machine between steps.
- `lua/prelude.lua` is used by both crates: names of actions, vectors, and the messages for mistakes. `lua/ops.rs` does the actions, mostly through `Me` of the blocks.
- Words that are called often (`turn`, `forward`, `random`, `distance_to`, `is_doing`, `holds`, `pressed`, `grounded`, `count_of`) and the axes go through `lua/near.rs`, a call with a number and two plain values. What does not fit there takes the usual way through `Desk::answer`, which also makes the message. The ignored test `what_words_cost` prints the price of each word: `turn` 0.3 us, `random` 0.2 us, `distance_to` 0.5 us, two to four times less than the usual way.
- In the editor the game library looks at the files four times a second. New text is taken when it runs and declares the same values (`shape`). `thrust-editor/src/builder/quick.rs` decides the same way that no build is needed. First values are compared only there, because the library holds them.
- Waiting has no coroutine, which could not be saved or rewound. `lua/flows.rs` cuts a function given to `when` into states before the machine reads the file, `lua/heads.rs` runs them with the same `Flow` as blocks: a number, a timer and a few kept numbers in `Memory`.
- The linker leaves the virtual machine out of a game without Lua: checked by searching an exported program.

## ThrustScript as built

- `thrust-play/src/lua/thrust.rs` turns a `.thrust` file into the text of a Lua script and is used by the game and by `thrust-play-build`. Every line stays on its line, so mistakes need no map. From there on everything is Lua: the same machine, the same states for waiting, the same replacement while the game runs, and the same cost.
- `words.rs` cuts the text, `parse.rs`, `event.rs` and `terms.rs` build the tree of `syntax.rs`, `names.rs` finds out which names are fields, shared or of an event, `value.rs` and `check.rs` compare kinds and inputs with the tables of `known.rs`, `speak.rs` writes the Lua. The editor takes its hints and colours from the same tables.
- Kinds are guessed, never asked for: a mistake is told only when it is certain, everything else is decided while the game runs. `friendly.rs` rewrites what the machine says then.
- `lua/kit.lua` holds the helpers: comparing, texts, lists that begin at 1 and complain, and things as values. A thing is a table with its number; `lua/others.rs` reads, changes and commands it in Rust.
- The text begins with `__calm()`. In such a file an event that still waits is not begun again, unlike in Lua and blocks, and `lua/flows/keeps.rs` gives every name of a waiting event a place in `Flow`, so that it outlives the wait and is saved and rewound with the thing.
- `wait` counts from the moment the last wait was over, not from the step in which it was noticed, so `every 1 { }` runs 60 times in a minute.
- `shared coins` without a value is checked against all scripts of the project by `thrust-play-build/src/told.rs`.

- `talk`, `choose`, `tell` and `ask` are written as loops that ask once in each step (`thrust/talks.rs`), so the states of `flows.rs` stayed as they were. The value of a waiting function goes through `kit.give` and `kit.gave`: nothing rests between the two, so nothing has to be saved.
- `TalkState` in `thrust-play/src/blocks/talk.rs` is one resource for the whole game: who asks, words, answers. It counts only while its thing asked in the last quarter of a second, so a removed thing or changed code leaves no window behind. `thrust-stage/src/flat/talk.rs` draws it.
- A language of its own for talks was tried with a translator: 639 letters against 720 with `talk` inside of ThrustScript, too little for a ninth language.

## Rules as built

- `rules/*.rules` are read as one text by `thrust-rules` of the engine. They are no scripts: `thrust-stage/src/rules.rs` reads the folder, looks four times a second in the editor, and hands the text to the game. So they work the same in projects with and without a build, and exports copy the folder.
- `Rulebook` in `thrust-play/src/rules.rs` is the only door for every language. It is an ordinary resource: `known` and `gone` hold what scripts said as text and are saved, rewound and taken to the next scene. The machine beside them is not saved; it is made again when it is missing or the text has changed.
- `rules/scene.rs` answers the words that rules use and nobody states. It reads them once before the scripts of a step and hands over only differences. Scripts cannot change them.
- A question solves the rules only if something changed since the last one, so a fact told by one script is known to the next in the same step.
- C# asks through the call it already has for parts, with the number `uint.MaxValue - 1`, and gets the answer as text.
- The editor checks the files with the same function as the stage (`rules::check`).

- A relation or a name that nobody has said, but that is one or two letters away from a known one, gives the event `rules.hint` once. Words are compared only when a question is read for the first time, at most 2048 words and 8 hints.
- Questions are read once and kept, so asking again is one look into a table. Names are compared with those of the last step instead of being looked up. Measured with `cargo run --release -p thrust-play --example rules_cost` on a Core i7-12700K: 37 ns a step without rules, 10 us with 500 things and rules that do not read the scene, 99 us when they read bodies and neighbours, 350 us while all move, 75 ns for a question, 1.2 us for a new fact with the question after it.

## Checks as built

- `checks/*.rules` belong to the editor alone: `thrust-editor/src/checks.rs`. The stage never reads them and exports leave them out.
- A thread of its own gets the things of the open scene, half a second after the last change. It reads files, script defaults and the other scenes only when files have changed or another scene was opened.
- One set of rules is made of `checks/common.rules` of the editor, `rules/` and `checks/` of the project, once per scene. If that cannot be read, `rules/` is left out, so a mistake there does not silence the checks. `facts.rs` gives only facts that some rule asks for.
- `areas.rs` fills the space between solid tiles on a grid of half a unit. A solid thing ends an area and borders on those beside it, so whether a way is open is decided by rules.
- `Rules::explain_whole` of the engine gives the reason. What is missing is shown first and followed through all rules, what is true only two steps deep, at most 40 lines. Only checks ask for it: `why` in a game still uses `explain`, so a game does no more work than before.
- `files.rs` finds uses with the search of the export (`only_used`), and words in quotes in scripts.

## Tools for agents as built

- `agents.rs` answers `--check`, `--ask`, `--facts`, `--show` and `--mcp` before anything of the window is made. All of them only read. `--mcp` speaks JSON-RPC, one message a line, and keeps nothing between calls.
- `agents/setup.rs` writes `AGENTS.md`, `CLAUDE.md` and `.mcp.json` into a project when it is made or when the user asks, never into an older project by itself. It changes only the part between its marks and the server `thrust`. Opening a project corrects the path of the program, as it does in `Cargo.toml`.
- `checks/ask.rs` puts the question as one more rule behind those of the project and takes `explain_whole` or `explain_missing` for the reason. Words that no fact and no rule knows are named, because a misspelt question looks like a *no*.
- `checks/facts.rs` normally collects only facts that rules ask for. `Book::all` collects every one, for `--facts`.

## Minds as built

- `minds/*.mind` go the same way as rules: `thrust-stage/src/rules.rs` reads them, `thrust-minds` of the engine walks through them. `thrust-play/src/minds/actor.rs` answers questions and does the deeds of the engine.
- Deeds of scripts cross no border between languages. The mind writes the name of the deed into the part `Mind`, a script sees it and writes the answer there. So a new language needs nothing but access to parts. Lua calls a function with the name of the deed on top of that.
- A single word is looked up in the parts of the thing, those of scripts first. Which parts have such a field is found out once, after each reload anew. Things asked for by name are looked up once per step for all characters.
- `sees` asks the bodies directly. `Physics::lend` puts them into the world as the resource `Sight` for rules, minds and scripts, `take_back` takes them out again before ways and physics, so `thrust-play` needs no physics. Before the first step of a scene nobody sees anything.
- `checks/deeds.rs` compares the deeds of all minds with functions and words in quotes of all scripts, on the thread of the checks. Its answer also carries where each deed is done, for F12 and for the button that makes a missing one.
- `desk/ink/links.rs` colours what belongs to rules and minds after the painter of each language is done, so no language needed new syntax. Names of deeds come from the same answer of the checks; while a mind does not parse, its last good deeds are kept.
- Rust systems get no world, so `Sight` answers them from what bodies looked like when they were last read, at most 16 steps ago.
- The running line needs nothing from the game: the editor reads `Mind.memory` of the chosen thing and asks `Mind::line` of the engine.
- Order of a step: rules, minds, scripts, linked values, ways, physics.
- `Formulas` uses the same formulas. A value is written only when it changes.
- `cargo run --release -p thrust-play --example minds_cost`: 1000 characters 340 us a step, 1000 linked values that all change 1.4 ms, most of it for writing a field by its name.

## Blocks as built

- `thrust-play-build/src/blocks`: `catalog.rs` is the only list of blocks (words, slots, code), `model.rs` the file, `make.rs` the compiler. The editor uses the same crate, so it cannot show a block the game does not know.
- A `.blocks` file becomes a part with its variables as fields, and one system. Shared variables of all files are fields of one resource, `Everyone`.
- A stack that begins with an event is a flow: a state machine with a number, a timer and a few counters in `Memory`, a field of the part. So a flow that waits is ordinary data, and rewinding, saving and reloading work without anything special. When the code of the file changes, its flows start again.
- Every round of `forever` and `repeat` takes one step of the game. `at once` does not wait.
- `speech.rs` is one table of pairs, a block and its line in Lua, used in both directions: `to_lua.rs` fills it in, `from_lua.rs` compares the syntax tree with it. What fits nothing becomes a `Lua` block with the text. Tests turn every template both ways, and `thrust-stage/src/loose.rs` plays the blocks and their Lua side by side and compares the worlds.
- A program with a `Lua` block is turned into Lua as a whole and runs as such; the lit block of a running stack is then not shown.
- `assets/blocks/*.block` are blocks written in Lua, read by `blocks/packs.rs`. In a program they are called `own:name`. A program that uses one runs as Lua: the text gets a function `block_name` of the part and the helpers of the file with the name of the block in front. `from_lua.rs` knows these functions again by their text. The known files are kept for each thread, so every thread that reads programs loads them first.
- Stacks without an event are kept in the file and not compiled.
- A block of one's own is compiled into every flow that calls it, once. `Flow.calls` holds where to return, `Flow.kept` the numbers of each call. A flow makes at most 200 000 jumps in a step and goes on in the next one.
- The editor finds the lit block by compiling the same program and looking up the state number of the flow.
- Blocks and Nodes draw the same tree. There is no second format for the graph, so the views cannot drift apart. The price: a value has one reader; to use it twice, put it in a variable.

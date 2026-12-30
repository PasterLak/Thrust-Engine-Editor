# ThrustEditor

An editor for ThrustEngine (`../ThrustEngine`), a separate project. Read `specs/00-vision.md` and `specs/10-architecture.md` first.

- Never change the engine from here. Write what is missing into `specs/50-roadmap.md`.
- Everything in the repository is in English. Text on the screen goes through `words.rs`, in English and Russian, and `words/german.rs`.
- No comments in code. Files stay under about 500 lines. No `unwrap` or `expect` outside tests. `unsafe` only in `gpu.rs`, `clipboard.rs` and `drops.rs` of `thrust-ui`, in `flat/gpu.rs` of `thrust-stage`, and in `thrust-play-build/src/csharp/host.rs`, which is compiled only into games with C# scripts.
- The interface thread never waits for anything.
- Editor-only code in `thrust-stage` belongs behind the `live` feature. Shipped games must not contain it.
- Check: `bash tools/check.sh`. Tests: `bash tools/test.sh`. Whole program without a window: `bash tools/drive.sh <script.json>`. Stored scenarios: `bash tools/ui-test.sh`. Random clicks in a sandbox, to find crashes: `bash tools/monkey.sh [sessions] [seed]`.
- Tests use `THRUST_EDITOR_HOME` and `THRUST_EDITOR_SILENT=1`, never the user's settings.
- With every change that users notice, update `docs/manual.md` (and `docs/building.md`) and the pictures in `docs/pictures` (taken with `tools/drive.sh`, no private paths in them) in the same commit. `README.md` stays short: only what matters most, at most one screen of text, never a line for each feature.

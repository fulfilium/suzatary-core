# A pull request's gate within 20 minutes

The gate aims for 42 of the newest 60 green gates within 20 minutes; 16 of 60 were when this
was measured. If fewer than 29 of the next 60 green gates end within 20 minutes with the changes
below in place, the model behind this work is wrong, and the open stages need another reading of
where the time goes.

## What holds a gate above 20 minutes

Two things do: the long browser lanes, and a moved git pin, which rebuilt the third-party crates.
Leaving more lanes out cannot reach the target, because most gates change code that nearly every
lane reads.

## What is built

- `registryLayer` in `nix/deps.nix` compiles the registry's crates apart from the crates pinned by
  revision, so a moved pin rebuilds the pinned crates alone.
- The timed scenes run in two lanes, `e2e-timed-1` and `e2e-timed-2`. They measure time, so the
  scenes that observe long tasks run alone.
- The galleries run in a lane for each width and scheme, and the `e2e` step's kept pass reads the
  server it drives.

| Lane | Before | Run 51308327204 | Run 51319973487 | Target |
|---|---|---|---|---|
| `middle-wide` | 17.2 | 11.0 | 11.1 | 12 |
| `phone-light` | 13.1 | 12.0 | 12.1 | |
| `phone-dark` | 12.6 | 12.1 | 11.8 | |
| `e2e-timed-1` | 18.4, as one lane | 17.1 | 13.4 | 13 |
| `e2e-timed-2` | | 11.2, one scene failed | 8.2 | |

Times are minutes of the whole lane.

## What is open

1. Count the next 60 green gates against the target.
2. Divide the timed scenes by length and not by position (`web/e2e/slice.ts`). By position, the
   first lane's two runs hold 584 and 500 seconds of scenes, and the second's 274 and 210.
3. Derive what `e2e` reads from cargo's metadata, and delete the hand-kept list `WEB_APP_SKIPS`
   (`app/tooling/src/steps/table.rs`).
4. Narrow what `nix-module` and `guards` read. Both declare `Paths::All`, so every change runs
   them.
5. Build the typesetter's dependencies as a layer in Prosopon's flake. About ten minutes of
   `build (web)` are that build.
6. Run each step in a tree that holds only the paths it declares, so a step that reads an
   undeclared file fails.

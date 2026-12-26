# A pull request's gate within 20 minutes

The gate aims for 42 of the newest 60 green gates within 20 minutes; 16 of 60 were when this
was measured. Of the first 60 green whole gates counted since, 4 ended within 20 minutes, under
the 29 at which the model behind this work is wrong. Without any wait for a machine it would have
been 13, because the web build (8.8 minutes) and the longest lane run one after the other, and 17
with the timed lane at 12 minutes. The longest wait of a job was 64 minutes at the median on
2026-12-23, 5 on 12-24 after drafts began to run three lanes, and 9 since. Dividing lanes does not
reach the aim.

## What holds a gate above 20 minutes

Two things do: the long browser lanes, and a moved git pin, which rebuilt the third-party crates.
Leaving more lanes out cannot reach the target, because most gates change code that nearly every
lane reads.

## What is built

- `registryLayer` in `nix/deps.nix` compiles the registry's crates apart from the crates pinned by
  revision, so a moved pin rebuilds the pinned crates alone.
- The timed scenes run in two lanes, `e2e-timed-1` and `e2e-timed-2`. They measure time, so the
  files that observe long tasks run alone. In each lane every shard takes a slice of each of the other
  timed files, by position (`web/e2e/slice.ts`), so no shard stands idle beside the longest file.
  A division by length would need a hand-kept list of times.
- A browser run starts only the fixture servers its files name.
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

The `e2e` step of `e2e-timed-1` took 860 s in run 51949821039, before a run started only its own servers and its shards shared files:

| Where | Seconds |
|---|---|
| Fixture build | 38 |
| `tiles`, the longest shard, while three shards stood idle | 481 |
| `bigstore`, alone after the shards | 86 |
| In no scene; the log does not time it | 255 |

Most of the last row is likely the start of every fixture server, once in each shard and once for
the files alone: 46 to 60 s a start on a 4-core machine. After the changes, that machine ran the
lane's step without the build in 292 s: 5 to 44 s to start the servers a shard names, and 36 to
112 s of `tiles` scenes a shard.

## What is open

1. Find where a gate's time goes, given the count above.
2. Derive what `e2e` reads from cargo's metadata, and delete the hand-kept list `WEB_APP_SKIPS`
   (`app/tooling/src/steps/table.rs`).
3. Narrow what `nix-module` and `guards` read. Both declare `Paths::All`, so every change runs
   them.
4. Build the typesetter's dependencies as a layer in Prosopon's flake. About ten minutes of
   `build (web)` are that build.
5. Run each step in a tree that holds only the paths it declares, so a step that reads an
   undeclared file fails.

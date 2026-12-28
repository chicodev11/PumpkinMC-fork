# Comparing with the vanilla server

Three tools, from "what matters" to "is it the same":

| Tool | Question |
| --- | --- |
| `compare.mjs` | Which vanilla classes have no counterpart in Rust, by name? `checked.txt` pins the classes already compared by hand. |
| `live/live.mjs` | Which of those does a real server run while someone plays? Writes `LIVE.md`, the order to work in. |
| [`../pumpkin-parity`](../pumpkin-parity) | Do the calculations and tables give the same results, bit for bit? |

## The unpacked server

`<vanilla>` below is a folder outside this repository. Nothing in it may be committed.

1. Put the `server.jar` of the version in there (the version manifest lists its address and hash).
2. Unpack the jars bundled in it (`META-INF/libraries/**` and `META-INF/versions/**`) into `<vanilla>/lib`, all in one folder.
3. In `<vanilla>`: `java -cp "lib/*" net.minecraft.data.Main --reports --output reports` (the reports land in `reports/reports`).

Java 25 and Node 24 are needed.

## live: what a real server runs

```
node tools/vanilla-compare/live/live.mjs run <vanilla>          # commands only, about half a minute
cargo build -p pumpkin-tester
node tools/vanilla-compare/live/live.mjs run <vanilla> --bot    # a headless player too, about 7 minutes
node tools/vanilla-compare/live/live.mjs report <vanilla> <srcs>
node tools/vanilla-compare/live/live.mjs methods <vanilla> <Class>...
```

`MethodTrace.java` is a Java agent that marks every method that ran, at startup and in play separately.
`scenario.mjs` drives the server over RCON, and with `--bot` a player (`pumpkin-tester` with `LIVE_BOT`)
that uses every item, opens the menus and meets every entity.

The report matches classes by name and only knows what the scenario reached. "Not run" does not mean
"not needed", and "a name in Rust" does not mean "the same": it is an order to work in, nothing more.

`triage.txt` sorts out the classes that need no comparison by hand: how the Java server is built
(`internal`), values that come from the generated data (`data`) and world generation (`worldgen`, which
is to be compared by generated chunks). The sorting goes by path and name, not by reading each class. If
one of them turns out to show in play, add it to a `keep` line.

## parity: the same results

```
cd <vanilla> && java -cp "lib/*" <repository>/tools/pumpkin-parity/Golden.java golden.txt \
  <repository>/tools/pumpkin-parity/components.txt
cargo run -p pumpkin-parity -- <vanilla>/golden.txt [name filter]
```

`Golden.java` calls vanilla with many inputs and tables (about 40 s, 1.6 million lines); the Rust side
answers the same calls and lists every function that differs, with examples. `PARITY_ALL=<file>` writes
all differences. To add a function: one `line(...)` in `Golden.java`, one arm in `functions.rs` or `data.rs`.

Known differences:

- Not in the samples: a potion effect's `hidden_effect` is not kept.
- `random_*`: `nextGaussian` can differ in the last bit, about once in some thousand draws. Java's
  `Math.log` is its own implementation, Rust uses the platform's.

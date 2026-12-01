# site-mrak

A one-page browser demo of mrak: Svelte 5 + Vite around mutsu's WebAssembly
build. Nothing runs on a server.

It has two views:

- **Playground**: an example per rak feature mrak has (naked strings,
  juxtaposition, the `->` arrow, dotty subscripts, leading dots on the topic)
  and an editor. Run executes the program twice, side by side: once in rak mode
  (mrak), once as plain Raku (mutsu). The difference between the panes is the
  demonstration, and it also shows the gate of ADR mrak-0003 at work.
- **irak session**: one long-lived rak interpreter, a line at a time, with
  history and continuation lines. It is mutsu's REPL core in rak mode, not irak.

## How rak mode reaches the browser

The wasm module is mutsu's own (`--features wasm`, the `Repl` class of
`src/lib.rs`). One export is added for mrak: `forceRakMode()` in the `mrak`
module of `src/lib.rs`, the wasm twin of what the `mrak` binary does. Every
main program the instance runs is then rak, since a `Repl` program has no file.

The flag is process-wide, so each interpreter lives in its own Web Worker with
its own wasm instance (`src/lib/worker.js`): the rak worker calls
`forceRakMode()` after loading, the Raku worker does not. A worker is also
terminated on a timeout or a trap, which discards a broken interpreter.

## Build and run

```sh
rustup target add wasm32-unknown-unknown   # once
.github/scripts/install-wasm-pack.sh       # once: pinned wasm-pack + wasm-opt
cd site-mrak
bun install
bun run wasm        # release wasm into public/pkg/ (wasm:dev skips wasm-opt)
bun run dev         # http://localhost:5173
bun run build       # static site in dist/
```

`public/pkg/`, `dist/` and `node_modules/` are git-ignored. `dist/` uses
relative URLs, so it can be served from any sub-path (GitHub Pages included).

## Layout

```
index.html                  the page shell
src/App.svelte              header, view tabs, footer
src/components/
  Playground.svelte         examples, editor, the two output panes
  Output.svelte             one output pane
  Repl.svelte               the rak session
src/lib/
  examples.js               the playground's programs
  interpreter.js            worker client: boot, run, reset, timeout
  worker.js                 one wasm instance per worker
scripts/build-wasm.sh       wasm-pack into public/pkg/
```

## Adding an example

Add an entry to `src/lib/examples.js` once the feature works under the native
`mrak -e`. Check that the Raku pane fails for the reason the blurb gives:
in rak a bare `.name` is a dotty subscript, so a method call in an example
meant to fail only on rak syntax keeps its parentheses (`@a.elems()`).

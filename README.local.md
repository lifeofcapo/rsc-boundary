# rsc-boundary

A static analyzer for Next.js App Router projects. It scans your `.js`, `.jsx`, `.ts` and
`.tsx` files and finds the most common Server/Client Component mistakes **before** they
crash your build or blow up at runtime — instead of you finding out from a confusing bundler
error or a broken page in production.

Written in Rust, built on top of [oxc](https://oxc.rs) (the same Rust-based parser that powers
Next.js's own Turbopack, Vite's Rolldown, and Biome).

![demo](./demo.gif)

> The demo above shows a real scan of a small test project with three intentional mistakes —
> every line of output is real tool output, nothing staged.

## What it catches

Next.js App Router splits every component into either a **Server Component** (the default —
runs only on the server, never ships to the browser) or a **Client Component** (opted into
with a `'use client'` directive at the top of the file — runs in the browser, can use state,
effects, event handlers). Mixing these up is the single most common class of bug in App
Router codebases, and the error messages you get from Next.js itself are often confusing
build failures or runtime crashes that don't point at the actual mistake.

`rsc-boundary` currently checks for two things:

### 1. React hooks or browser APIs used in a Server Component

```tsx
// app/counter.tsx — no "use client" directive, so this is a Server Component
import { useState } from "react";

export default function Counter() {
  const [count, setCount] = useState(0); // will crash — hooks don't exist on the server
  return <button onClick={() => setCount(count + 1)}>{count}</button>;
}
```

`rsc-boundary` flags `useState` (along with every other hook — `useEffect`, `useRef`,
`useContext`, and so on) and browser globals (`window`, `document`, `localStorage`,
`sessionStorage`, `navigator`) used anywhere in a file that doesn't start with `'use client'`.
The fix is almost always either adding the directive, or moving the interactive bit into its
own small Client Component.

### 2. A Client Component that transitively imports `server-only` code

Next.js has a convention (the [`server-only`](https://www.npmjs.com/package/server-only)
package) for marking a module as never allowed to reach the browser bundle — typically
because it touches a database, reads a secret environment variable, or calls a private API.
If a Client Component imports that module, even indirectly through two or three other files,
the build fails — but figuring out _which_ import chain caused it can mean reading a wall of
bundler output.

```ts
// lib/db.ts
import "server-only";
export function getApiKey() {
  return process.env.SECRET_API_KEY;
}
```

```tsx
// components/widget.tsx
"use client";
import { getApiKey } from "@/lib/db"; // leaks a server-only module into the client bundle

export default function Widget() {
  return <div>{getApiKey()}</div>;
}
```

`rsc-boundary` builds a project-wide import graph (including `tsconfig.json`/`jsconfig.json`
`paths` aliases like `@/*`) and reports the exact chain of imports that leads from your Client
Component to the `server-only` module, so you know exactly which file to fix.

Both rules work identically on `.js`, `.jsx`, `.ts` and `.tsx` files — the file extension only
changes how the parser reads the syntax, not which checks run.

## Installation

You don't need to know Rust to use this — you just need the Rust toolchain installed once,
the same way you'd need Node.js installed to run a JavaScript tool.

### Step 1 — install Rust (one-time, ~2 minutes)

If you don't already have Rust, install it with the official installer:

**macOS / Linux:**

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

Follow the prompts (the default options are fine), then restart your terminal, or run:

```bash
source "$HOME/.cargo/env"
```

**Windows:** download and run [rustup-init.exe](https://rustup.rs) and follow the prompts.

Check it worked:

```bash
cargo --version
```

You should see something like `cargo 1.XX.0`.

### Step 2 — build rsc-boundary

Unzip this project folder, then from inside it:

```bash
cd rsc-boundary
cargo build --release
```

This takes anywhere from 30 seconds to a couple of minutes the first time (it's compiling the
parser and all dependencies). You'll see a lot of `Compiling ...` lines — that's normal.

When it finishes, your compiled tool is at:

```
target/release/rsc-boundary        # macOS / Linux
target\release\rsc-boundary.exe     # Windows
```

### Step 3 (optional) — install it so you can run it from anywhere

```bash
cargo install --path .
```

This copies the binary into `~/.cargo/bin/`, which the Rust installer already added to your
`PATH`. After this, you can just type `rsc-boundary` from any folder, in any project.

If you'd rather not install it globally, you can always run it with the full path instead,
e.g. `./target/release/rsc-boundary` from inside the `rsc-boundary` folder.

## Usage

Run it against your Next.js project's `app` directory (or the whole project root — it skips
`node_modules`, `.next`, `dist` and `build` automatically):

```bash
rsc-boundary /path/to/your/project
```

Or, from inside your project folder:

```bash
rsc-boundary .
```

If you only want to check your `app` directory:

```bash
rsc-boundary app
```

### Reading the output

```
app/bad-server.tsx:4:29: error: `useState` used in a Server Component (no "use client" directive) — this will fail at runtime. Add "use client" at the top of the file, or move this logic into a separate Client Component. [server-uses-client-api]

✗ 1 error(s), 0 warning(s) across 42 files
```

Each line is `file:line:column: message [rule-name]` — the same format used by compilers and
linters, so if you use VS Code or another editor with a terminal that recognizes
`file:line:column`, you can usually click straight through to the exact spot.

If no issues are found, you'll see:

```
✓ scanned 42 files, no boundary issues found
```

The tool exits with a non-zero exit code whenever it finds something, which means you can drop
it straight into a CI pipeline or a pre-commit hook:

```bash
# in package.json, or a CI step
rsc-boundary ./app || exit 1
```

### Flags

```
rsc-boundary [OPTIONS] [PATH]

Arguments:
  [PATH]  Directory to scan (typically your app/ folder, or project root) [default: .]

Options:
      --verbose  Print every scanned file, even ones with no issues
  -h, --help     Print help
  -V, --version  Print version
```

## How it works, briefly

1. Walks the target directory (respecting `.gitignore`) and collects every file with a
   `.js`/`.jsx`/`.ts`/`.tsx` extension.
2. Parses each one in parallel using [oxc](https://oxc.rs), a very fast Rust-based
   JavaScript/TypeScript parser (the same engine class of tool as Turbopack and Rolldown).
3. For each file, detects whether it's a Server or Client Component by checking for the
   `'use client'` directive, and records which client-only APIs and imports it uses.
4. Assembles all of that into a project-wide import graph — resolving relative imports and
   `tsconfig.json`/`jsconfig.json` path aliases (`@/*` and similar) to real files on disk.
5. Runs each rule against the graph and prints anything it finds.

## Project layout

```
src/
  main.rs       CLI entry point, orchestrates the pipeline, prints results
  scan.rs       walks the directory, finds parseable files
  extract.rs    parses one file with oxc, extracts the facts rules need
  resolver.rs   resolves import specifiers (relative + tsconfig paths) to real files
  graph.rs      the project-wide import graph built from every file's facts
  rules.rs      the actual boundary rules, run against the graph
  model.rs      shared data types
  source_pos.rs byte-offset → line/column, and path display helpers
scripts/
  make_demo_gif.py   regenerates demo.gif from real tool output (see below)
```

## Extending it

Adding a new rule is the main way this project grows. The shape to follow is in
`src/rules.rs`: each rule reads from the already-built `ImportGraph` (so cross-file checks are
"free" once a fact is in the graph) and pushes a `Finding` with a clear, actionable message.

Ideas for next rules (not yet implemented):

- Flagging a Client Component boundary that's drawn too high (a `'use client'` component that
  itself does nothing interactive, wrapping components that could stay on the server).
- Prop-drilling heuristics: a Client Component receiving a large object/array prop from a
  Server Component parent, where passing `children` instead would keep more of the tree server-rendered.
- Zustand-specific checks: store selectors used without `useShallow`, causing unnecessary
  re-renders.

cargo build --release

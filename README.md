# rsc-boundary

[![ci](https://github.com/lifeofcapo/rsc-boundary/actions/workflows/ci.yml/badge.svg)](https://github.com/lifeofcapo/rsc-boundary/actions/workflows/ci.yml)
[![crates.io](https://img.shields.io/crates/v/rsc-boundary.svg)](https://crates.io/crates/rsc-boundary)
[![release](https://img.shields.io/github/v/release/lifeofcapo/rsc-boundary)](https://github.com/lifeofcapo/rsc-boundary/releases/latest)
[![license](https://img.shields.io/badge/license-MIT-blue.svg)](./LICENSE)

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
  const [count, setCount] = useState(0); // 💥 will crash — hooks don't exist on the server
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
the build fails — but figuring out *which* import chain caused it can mean reading a wall of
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
'use client';
import { getApiKey } from "@/lib/db"; // 💥 leaks a server-only module into the client bundle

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

Pick whichever of these feels most natural — all three end up with a `rsc-boundary` command
you can run from anywhere. None of them require you to know Rust.

### Option A — install script (fastest, no Rust required)

```bash
curl --proto '=https' --tlsv1.2 -sSf https://raw.githubusercontent.com/lifeofcapo/rsc-boundary/main/install.sh | sh
```

This detects your OS/architecture, downloads the matching pre-built binary from the
[latest GitHub Release](https://github.com/lifeofcapo/rsc-boundary/releases/latest), and
installs it to `~/.local/bin`. If that folder isn't already on your `PATH`, the script tells
you the one line to add to your shell profile.

Windows: download the `.zip` for your platform directly from the
[releases page](https://github.com/lifeofcapo/rsc-boundary/releases/latest), extract it, and
either run `rsc-boundary.exe` with its full path or add that folder to your `PATH`.

### Option B — `cargo install` (if you already have Rust, or want it from crates.io)

```bash
cargo install rsc-boundary
```

This downloads the source from [crates.io](https://crates.io/crates/rsc-boundary), compiles
it, and installs the binary into `~/.cargo/bin` (already on your `PATH` if you installed Rust
with [rustup](https://rustup.rs)). If you don't have Rust yet, install it first:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source "$HOME/.cargo/env"   # or restart your terminal
```

### Option C — build from this source checkout

Useful if you cloned or unzipped the repo and want to build exactly what's in it (including
any local changes):

```bash
cd rsc-boundary
cargo build --release
```

The compiled binary ends up at `target/release/rsc-boundary` (or
`target\release\rsc-boundary.exe` on Windows). To put it on your `PATH` instead of running it
by full path every time:

```bash
cargo install --path .
```

### Verifying it worked

```bash
rsc-boundary --version
```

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

## Regenerating the demo GIF

`scripts/make_demo_gif.py` renders `demo.gif` from the **real, captured stdout** of a run
against a small fixture project (not a mockup) — it just animates the typing and reveal so it
reads well as a GIF. Requires Python 3 with Pillow (`pip install pillow`):

```bash
python3 scripts/make_demo_gif.py
```

## Releasing a new version

This repo has three GitHub Actions workflows under `.github/workflows/`:

- **`ci.yml`** — runs on every push/PR: `cargo build` + `cargo clippy`. This is what gives the
  repo its green checkmark; nothing to set up, it just works once the repo is on GitHub.
- **`release.yml`** — runs when you push a tag like `v0.1.0`: builds the binary for Linux
  (x86_64 + arm64), macOS (Intel + Apple Silicon) and Windows, and attaches each as a
  downloadable archive to a GitHub Release. This is what `install.sh` and Option A above
  download from.
- **`publish-crate.yml`** — runs on the same tag push: publishes the crate to crates.io, so
  `cargo install rsc-boundary` (Option B above) picks up the new version too.

### Day-to-day: cutting a release

Once the one-time setup below is done, releasing a new version is just:

```bash
# bump the version number in Cargo.toml first, then:
git add Cargo.toml
git commit -m "release: v0.2.0"
git tag v0.2.0
git push origin main --tags
```

Pushing the tag triggers both `release.yml` and `publish-crate.yml` automatically. Check the
**Actions** tab on GitHub to watch them run — after a few minutes you'll have a new GitHub
Release with binaries attached, and a new version live on crates.io.

### One-time setup (do this once, before your first tagged release)

**1. Publish the very first version of the crate manually.** crates.io's Trusted Publishing
(what `publish-crate.yml` uses) can authorize *publishing new versions* of a crate that
already exists, but it can't create the crate in the first place — that first `cargo publish`
has to come from your own machine, authenticated with your own crates.io account:

```bash
cargo login            # opens crates.io to grab an API token, paste it in when prompted
cargo publish          # publishes rsc-boundary 0.1.0 from Cargo.toml as it stands
```

**2. Link this GitHub repo to the crate on crates.io.** Go to
`https://crates.io/crates/rsc-boundary/settings`, find **Trusted Publishing**, and add a
publisher with:
- Repository: `lifeofcapo/rsc-boundary`
- Workflow filename: `publish-crate.yml`
- Environment: leave blank unless you've set one up

After that, every future tag push publishes itself — no token to rotate, nothing stored as a
GitHub secret.

**3. Nothing to configure for `release.yml`.** It only uses the automatically-provided
`GITHUB_TOKEN`, which every GitHub Actions run already has.

## License

MIT — do whatever you want with it.

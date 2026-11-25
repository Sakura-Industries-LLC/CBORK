# Kizz build and checks

Run these commands from the repository root on x86-64 Linux with Kizz 0.0.1 or later on your path.

| Command | Work |
| --- | --- |
| `kizz build build` | Build the native release CLI at `target/kizz/release/cbork`. |
| `kizz build release` | Build the four GitHub release targets listed in the [CLI build tasks](crates/cbork/kizz.md). |
| `kizz build ci` | Check formatting, spelling, lints, dependency licenses and bans, tests, and CLI behavior. |
| `kizz build fix` | Apply available Rust and Markdown fixes. |
| `kizz build fix+ci` | Apply available fixes and run the remaining CI checks. |
| `kizz run fix-ci` | Run `kizz build fix+ci` in the development environment. |

Use `kizz build ci+release` to run the host checks and compile the release matrix in one build.

Install the workspace Rust toolchain, a host C compiler, and `make`.
For `ci`, install Clippy, cargo-nextest, cargo-deny 0.20.2 or later, rumdl, and cspell.
Both `ci` and `fix` use nightly rustfmt for the workspace's formatting options.

## Fix and check in the development environment

`kizz run fix-ci` requires Kizz 0.0.2 or later.
The launcher runs without tracing or caching so the nested Kizz build can trace its own commands.
It runs directly when `SAKURA_DEV_WORKSPACE=1`.
Otherwise, it uses Podman to run the build in `sakura-dev-tools:latest` with the repository mounted at `/repo`.
The repository bind mount exposes the host's Git-ignored `.cache/kizz/container` as `/repo/.cache/kizz/container`.
Container builds use that directory and a stable hostname so later runs can reuse the cache.
Direct builds use the `fix-ci` subdirectory of the caller's Kizz cache to give the nested build its own lock.
Set `CONTAINER_RUNTIME` or `DEVTOOLS_IMAGE` to override those defaults.
The launcher reads these settings from the environment and falls back to the repository's `.env` file.

```starlark name=fix-ci cache=never
load("scripts/kizz/container.star", "fix_ci")

fix_ci()
```

## Rust formatting

```starlark ci fix name=rust-format
load("scripts/kizz/rust.star", "cargo")

mode = [] if "fix" in task.selected else ["--check"]
cargo("+nightly", "fmt", "--all", mode)
```

## Rust lints

Cargo steps track workspace inputs, `Cargo.lock`, and build artifacts.
They ignore Cargo's registry cache, global cache bookkeeping, and generated compiler state.

```starlark ci fix name=clippy
load("scripts/kizz/rust.star", "TARGET_DIR", "cargo")

options = ["--workspace", "--all-targets", "--locked", "--target-dir", TARGET_DIR]
if "fix" in task.selected:
    cargo("clippy", "--fix", "--allow-dirty", "--allow-staged", options, always = True)
    cargo("+nightly", "fmt", "--all")
cargo("clippy", options, "--", "-D", "warnings", always = True)
```

## Markdown

```starlark ci fix name=markdown
load("scripts/kizz/common.star", "command")

mode = ["--fix"] if "fix" in task.selected else []
command("rumdl", "check", "--no-cache", mode, ".")
```

## Spelling

```starlark ci name=spelling
load("scripts/kizz/common.star", "command")

command("cspell", "lint", "--config", "cspell.json", "--no-progress", ".")
```

## Dependency licenses and bans

```starlark ci name=dependency-policy
load("scripts/kizz/rust.star", "cargo")

# Podman regenerates /etc/hosts on each run. Cargo.lock pins the packages checked here.
cargo("deny", "--locked", "check", "licenses", "bans", ignore = ["/etc/hosts"])
```

## Rust tests

```starlark ci name=rust-tests
load("scripts/kizz/rust.star", "TARGET_DIR", "cargo")

cargo("nextest", "run", "--workspace", "--release", "--locked", "--target-dir", TARGET_DIR, always = True)
```

## Native CLI

```starlark build ci name=native
load("scripts/kizz/rust.star", "build_native", "check_cli")

if "ci" in task.selected:
    check_cli()
else:
    build_native()
```

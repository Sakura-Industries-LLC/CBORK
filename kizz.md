# Kizz build and checks

Run these commands from the repository root on x86-64 Linux with Kizz 0.0.1 or later on your path.

GitHub CI installs tools from `mise.toml`.
In the development container, Kizz checks those pins against `/toolchain/mise.toml` without installing anything.

| Command | Work |
| --- | --- |
| `kizz build build` | Build the native release CLI at `target/kizz/release/cbork`. |
| `kizz build release` | Build the five GitHub release targets listed in the [CLI build tasks](crates/cbork/kizz.md). |
| `kizz run build-test` | Build the five release targets in the development container without running CI checks or packaging. |
| `kizz build ci` | Check formatting, spelling, lints, dependency licenses and bans, tests, and CLI behavior. |
| `kizz build fix` | Apply available Rust and Markdown fixes. |
| `kizz build fix+ci` | Apply available fixes and run the remaining CI checks. |
| `kizz run fix-ci` | Run `kizz build fix+ci` in the development environment. |
| `kizz run why` | Show why each command in the most recent development build ran or was cached. |

Use `kizz build ci+release` to run the host checks and compile the release matrix in one build.

Install the workspace Rust toolchain, a host C compiler, and `make`.
For `ci`, install Clippy, cargo-nextest, cargo-deny 0.20.2 or later, rumdl, and cspell.
Both `ci` and `fix` use nightly rustfmt for the workspace's formatting options.

## Synchronize tool pins

In the development container, `ci` reports every mismatched pin and every tool missing from `/toolchain/mise.toml`.
The `fix` target updates only versions of tools declared in both files and still fails for unvendored tools.
The task runs only when `SAKURA_DEV_WORKSPACE=1` and the image manifest exists.

```starlark ci fix name=sync-mise
load("scripts/kizz/common.star", "python")

env.inherit("SAKURA_DEV_WORKSPACE")
mode = "fix" if "fix" in task.selected else "check"
python("scripts/sync-mise.py", mode)
```

## Fix and check in the development environment

Both launchers require Kizz 0.0.2 or later and run without tracing or caching.
They run directly when `SAKURA_DEV_WORKSPACE=1`.
Otherwise, Podman runs the command in `sakura-dev-tools:latest` with the worktree mounted at `/repo`.
The repository bind mount exposes the Git-ignored `.cache/kizz/container` to the container.
Container builds use that directory and a stable hostname so later runs can reuse the cache.
Direct builds use the `fix-ci` subdirectory of the caller's Kizz cache to give the nested build its own lock.
Set `CONTAINER_RUNTIME` or `DEVTOOLS_IMAGE` to override those defaults.
The launcher reads these settings from the environment and falls back to the repository's `.env` file.

```starlark name=fix-ci cache=never
load("scripts/kizz/container.star", "run_dev_kizz")

run_dev_kizz("build", "fix+ci")
```

## Try the release cross-builds locally

`kizz run build-test` uses the container’s existing cross-build tools and Rust targets.
It runs the same release build tasks as GitHub, without installing tools, testing, packaging, or publishing.

```starlark name=build-test cache=never
load("scripts/kizz/container.star", "run_dev_kizz")

run_dev_kizz("build", "release")
```

## Explain the most recent development build

`kizz run why` reads the same cache as `kizz run fix-ci`.
Use `kizz run why -- --cached=false` to show only tasks that ran a command.

```starlark name=why cache=never
load("scripts/kizz/container.star", "run_dev_kizz")

run_dev_kizz("why", task.args)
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
Only the native and release builds write final artifacts to `target/kizz`.
Lints and tests share the intermediate files there and write their own final artifacts to `target/kizz/clippy`
and `target/kizz/nextest`.

```starlark ci fix name=clippy
load("scripts/kizz/rust.star", "cargo", "check_dirs")

options = ["--workspace", "--all-targets", "--locked", "--release", check_dirs("clippy")]
ignore = ["/etc/hosts"] if env.caller("SAKURA_DEV_WORKSPACE", "") == "1" else []
if "fix" in task.selected:
    # A bind-mounted Git worktree can point to metadata outside the container.
    cargo("clippy", "--fix", "--allow-dirty", "--allow-staged", "--allow-no-vcs", options, ignore = ignore)
    cargo("+nightly", "fmt", "--all")
cargo("clippy", options, "--", "-D", "warnings", ignore = ignore)
```

## Markdown

```starlark ci fix name=markdown
load("scripts/kizz/common.star", "command")

mode = ["--fix"] if "fix" in task.selected else []
command("rumdl", "check", "--no-cache", mode, ".")
```

## Project dictionary

The `fix` target sorts the project dictionary and removes exact duplicate entries.

```starlark fix name=project-dictionary
load("scripts/kizz/common.star", "python")

python("-c", """
# cspell:ignore pathlib splitlines
from pathlib import Path

dictionary = Path(".config/dictionaries/project.dic")
original = dictionary.read_text(encoding="utf-8")
words = sorted(set(original.splitlines()))
updated = "".join(word + "\\n" for word in words)
if updated != original:
    dictionary.write_text(updated, encoding="utf-8")
""")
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
load("scripts/kizz/rust.star", "cargo", "check_dirs")

cargo(
    "nextest", "run", "--workspace", "--release", "--locked", check_dirs("nextest"),
    ignore = ["/etc/hosts", "/tmp", "/tmp/**"],
)
```

## Native CLI

```starlark build ci name=native
load("scripts/kizz/rust.star", "build_native", "check_cli")

if "ci" in task.selected:
    check_cli()
else:
    build_native()
```

## Trigger a GitHub release

Run `kizz run release` from the committed checkout you want to publish.
The task reads the `cbork` crate version, creates `v<version>`, and pushes only that tag to `origin`.
The tag triggers the [GitHub release workflow](.github/workflows/release.yml).
If the push fails, rerun the task from the same commit.
The task refuses to move a tag that already points to another commit.

```starlark name=release cache=never
load("scripts/kizz/release.star", "publish_tag")

publish_tag()
```

## Remove a failed release tag

Run `kizz run unrelease` before changing the crate version to remove its release tag from `origin` and the local checkout.
The task refuses to delete mismatched local and remote tags.
It does not delete a published GitHub release or its artifacts.

```starlark name=unrelease cache=never
load("scripts/kizz/release.star", "remove_tag")

remove_tag()
```

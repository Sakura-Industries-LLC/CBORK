# CLI release builds

These targets match the [GitHub release matrix](../../.github/workflows/release.yml).
From the repository root, run `kizz build release` for all five or `kizz build <triple>` for one.
Each binary is written to `target/kizz/<triple>/release/cbork`, with an `.exe` suffix on Windows.

Install the Rust standard library for each target you plan to build.

```sh
rustup target add x86_64-unknown-linux-musl aarch64-unknown-linux-musl \
    x86_64-pc-windows-msvc aarch64-apple-darwin x86_64-apple-darwin
```

The Linux and macOS builds use [cargo-zigbuild] with Zig for both Rust linking and C compilation.
The Windows build uses [cargo-xwin] with Clang, LLD, and LLVM tools.
Cargo-xwin can provision the Microsoft CRT and Windows SDK, so the Windows build may reach any host.
Its documentation links to their license terms.

```sh
cargo install --locked cargo-zigbuild cargo-xwin
```

## Linux x86-64

```starlark linux-x86-64 tags=[release,x86_64-unknown-linux-musl] runnable
load("../../scripts/kizz/rust.star", "build_with_zig")

build_with_zig("x86_64-unknown-linux-musl")
```

## Linux ARM64

The settings from the release workflow support kernels with up to 64 KiB pages and keep atomics inline when compiling jemalloc.

```starlark linux-arm64 tags=[release,aarch64-unknown-linux-musl] runnable
load("../../scripts/kizz/rust.star", "build_with_zig")

build_with_zig("aarch64-unknown-linux-musl", {
    "JEMALLOC_SYS_WITH_LG_PAGE": "16",
    "CFLAGS_aarch64_unknown_linux_musl": "-mno-outline-atomics",
    # Keep Zig for C compilation, but use Rust's ELF linker to preserve
    # the Cortex-A53 erratum workaround rejected by Zig's linker driver.
    "RUSTFLAGS": "--cap-lints=warn -Clinker=rust-lld -Clinker-flavor=ld.lld",
})
```

## Windows x86-64

```starlark windows-x86-64 tags=[release,x86_64-pc-windows-msvc] runnable
load("../../scripts/kizz/rust.star", "build_release")

env.inherit("XWIN_CACHE_DIR")
# Cargo-xwin downloads the Microsoft CRT and Windows SDK from Microsoft's servers when its cache lacks them.
build_release("x86_64-pc-windows-msvc", ["xwin", "build"], network = True)
```

## macOS

Jemalloc, pulled in by the Markdown linter, includes a Darwin header that Zig does not ship.
GitHub provisions the pinned macOS SDK before building either target.
The container build uses the SDK already available at `SDKROOT` inside the container.
Both builds default to a minimum macOS version of 11.0.
Set `MACOSX_DEPLOYMENT_TARGET` to override it.

### ARM64

```starlark macos-arm64 tags=[release,aarch64-apple-darwin] runnable
load("../../scripts/kizz/rust.star", "build_macos")

build_macos("aarch64-apple-darwin")
```

### x86-64

```starlark macos-x86-64 tags=[release,x86_64-apple-darwin] runnable
load("../../scripts/kizz/rust.star", "build_macos")

build_macos("x86_64-apple-darwin")
```

[cargo-zigbuild]: https://github.com/rust-cross/cargo-zigbuild
[cargo-xwin]: https://github.com/rust-cross/cargo-xwin

# CLI release builds

These targets match the [GitHub release matrix](../../.github/workflows/release.yml).
From the repository root, run `kizz build release` for all four or `kizz build <triple>` for one.
Each binary is written to `target/kizz/<triple>/release/cbork`, with an `.exe` suffix on Windows.

Install the Rust standard library for each target you plan to build.

```sh
rustup target add x86_64-unknown-linux-musl aarch64-unknown-linux-musl \
    x86_64-pc-windows-msvc aarch64-apple-darwin
```

The Linux and macOS builds use [cargo-zigbuild] with Zig for both Rust linking and C compilation.
The Windows build uses [cargo-xwin] with Clang, LLD, and LLVM tools.
Cargo-xwin can provision the Microsoft CRT and Windows SDK.
Its documentation links to their license terms.

```sh
cargo install --locked cargo-zigbuild cargo-xwin
```

## Linux x86-64

```starlark release x86_64-unknown-linux-musl name=linux-x86-64
load("../../scripts/kizz/rust.star", "build_with_zig")

build_with_zig("x86_64-unknown-linux-musl")
```

## Linux ARM64

The settings from the release workflow support kernels with up to 64 KiB pages and keep atomics inline when compiling jemalloc.

```starlark release aarch64-unknown-linux-musl name=linux-arm64
load("../../scripts/kizz/rust.star", "build_with_zig")

build_with_zig("aarch64-unknown-linux-musl", {
    "JEMALLOC_SYS_WITH_LG_PAGE": "16",
    "CFLAGS_aarch64_unknown_linux_musl": "-mno-outline-atomics",
})
```

## Windows x86-64

```starlark release x86_64-pc-windows-msvc name=windows-x86-64
load("../../scripts/kizz/rust.star", "build_release")

env.inherit("XWIN_CACHE_DIR")
build_release("x86_64-pc-windows-msvc", ["xwin", "build"])
```

## macOS ARM64

Set `SDKROOT` to the absolute path of a macOS SDK that includes the Security and CoreFoundation frameworks.
The minimum macOS version defaults to 11.0, matching Rust's Apple ARM64 default.
Set `MACOSX_DEPLOYMENT_TARGET` to override it.

```starlark release aarch64-apple-darwin name=macos-arm64
load("../../scripts/kizz/rust.star", "build_with_zig")

sdk = env.caller("SDKROOT")
if not sdk or not sdk.startswith("/") or not fs.exists(sdk + "/System/Library/Frameworks"):
    fail("Set SDKROOT to the absolute path of a macOS SDK with system frameworks.")
env.inherit("SDKROOT")
env.set("MACOSX_DEPLOYMENT_TARGET", env.caller("MACOSX_DEPLOYMENT_TARGET", "11.0"))
build_with_zig("aarch64-apple-darwin")
```

[cargo-zigbuild]: https://github.com/rust-cross/cargo-zigbuild
[cargo-xwin]: https://github.com/rust-cross/cargo-xwin

load("common.star", "command", "python")
load("stdlib.star", "CRATES_IO", "cargo_ignores", "cargo_registry_ignores", stdlib_cargo = "cargo")

TARGET_DIR = "target/kizz"

# Every command here runs with `--locked`, so Cargo.lock names every registry package,
# and the registry cache is disposable. Cargo downloads only what that cache lacks.
def cargo(*args, cwd = ".", variables = None, always = False, ignore = [], network = CRATES_IO):
    env.inherit("PATH", "HOME", "TMPDIR", "XDG_CACHE_HOME", "XDG_CONFIG_HOME")
    env.inherit("CARGO_HOME", "RUSTUP_HOME", "RUSTUP_TOOLCHAIN", "CARGO_BUILD_JOBS")
    stdlib_cargo(
        args, cwd = cwd, env = variables, always = always, network = network,
        ignore = cargo_ignores(target_dir = cwd + "/target") + cargo_registry_ignores() + ignore,
    )

def check_dirs(name):
    # Only the final build writes its artifacts to TARGET_DIR. Every other
    # Cargo command shares the intermediate files there and keeps its own
    # final artifacts apart, so no two commands produce the same output file.
    return [
        "--target-dir", TARGET_DIR + "/" + name,
        "--config", "build.build-dir=\"" + TARGET_DIR + "\"",
    ]

def build_native():
    cargo("build", "--release", "--locked", "-p", "cbork", "--target-dir", TARGET_DIR)

def build_release(target, subcommand, variables = {}, network = CRATES_IO):
    build_env = {"RUSTFLAGS": "--cap-lints=warn"}
    build_env.update(variables)
    cargo(
        subcommand,
        "--release", "--locked", "-p", "cbork",
        "--target", target, "--target-dir", TARGET_DIR,
        cwd = task.dir.rsplit("/", 2)[0], variables = build_env, network = network,
    )

def build_with_zig(target, variables = {}):
    env.inherit("CARGO_ZIGBUILD_ZIG_PATH", "CARGO_ZIGBUILD_CACHE_DIR", "ZIG_GLOBAL_CACHE_DIR")
    build_release(target, "zigbuild", variables)

def build_macos(target):
    sdk = env.caller("SDKROOT")
    if not sdk or not sdk.startswith("/"):
        fail("Set SDKROOT to the absolute path of a macOS SDK inside the build environment.")
    env.inherit("SDKROOT")
    env.set("MACOSX_DEPLOYMENT_TARGET", env.caller("MACOSX_DEPLOYMENT_TARGET", "11.0"))
    # Zig can search its bundled headers even with -isysroot. Add the SDK
    # headers explicitly; jemalloc also copies these flags into CPPFLAGS.
    build_with_zig(target, {
        "CFLAGS_" + target.replace("-", "_"): "-isysroot " + sdk + " -isystem " + sdk + "/usr/include",
        # Cargo also builds host dependencies; their pkg-config probes must
        # not pick up cargo-zigbuild's Darwin sysroot.
        "HOST_PKG_CONFIG_SYSROOT_DIR": "/",
    })

def check_cli():
    build_native()
    binary = task.dir + "/" + TARGET_DIR + "/release/cbork"
    python("scripts/cli-e2e.py", binary)
    command(binary, "--help")
    for directory in ["cddl/rfc-std", "cddl/vectors/rfc", "cddl/vectors/project/map-key"]:
        command(binary, "lint", "--strict", directory)
    command("bash", "scripts/test-vectors.sh", env = {"CBORK": binary})
    command("bash", "scripts/render-roundtrip-all.sh", env = {"CBORK_BIN": binary})

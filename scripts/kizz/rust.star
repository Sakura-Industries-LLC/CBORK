load("common.star", "command")

TARGET_DIR = "target/kizz"

def cargo(*args, cwd = ".", variables = None, always = False, ignore = []):
    env.inherit("CARGO_HOME", "RUSTUP_HOME", "RUSTUP_TOOLCHAIN", "CARGO_BUILD_JOBS")
    command("cargo", args, cwd = cwd, env = variables, always = always, ignore = cargo_ignores(cwd) + ignore)

def cargo_ignores(cwd):
    target = cwd + "/" + TARGET_DIR
    patterns = [target + suffix for suffix in [
        "/.rustc_info.json",
        "/**/{.cargo-lock,.cargo-artifact-lock,.cargo-build-lock}",
        "/**/{.fingerprint,incremental}",
        "/**/{.fingerprint,incremental}/**",
        "/**/build/*/*/{fingerprint,run}",
        "/**/build/*/*/{fingerprint,run}/**",
        "/**/build/*/*/out/build_script_build",
        "/**/build/*/*/out/build_script_build.exe",
        "/**/build/cbork/*/out/{cbork,cbork.exe}",
        "/**/build/*/*/out/*.d",
        "/**/build/*/*/out/*.rmeta",  # cspell:ignore rmeta
        # Cargo reads each dependency-info file to decide freshness, then rewrites it.
        "/**/release/*.d",
    ]]
    # Cargo subcommands such as cargo-deny also run metadata in Cargo's default target directory.
    patterns.append(cwd + "/target/.rustc_info.json")

    cargo_home = env.caller("CARGO_HOME")
    if cargo_home and not cargo_home.startswith("/"):
        cargo_home = cwd + "/" + cargo_home
    if not cargo_home and env.caller("HOME"):
        cargo_home = "~/.cargo"
    if cargo_home:
        # Locked registry packages are reproducible from Cargo.lock and unpacked on demand.
        patterns.extend([cargo_home + suffix for suffix in [
            "/registry",
            "/registry/**",
            "/.global-cache",
            "/.global-cache-{journal,shm,wal}",
            "/.package-cache",
            "/.package-cache-mutate",
        ]])
    return patterns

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

def build_release(target, subcommand, variables = {}):
    build_env = {"RUSTFLAGS": "--cap-lints=warn"}
    build_env.update(variables)
    cargo(
        subcommand,
        "--release", "--locked", "-p", "cbork",
        "--target", target, "--target-dir", TARGET_DIR,
        cwd = task.dir.rsplit("/", 2)[0], variables = build_env,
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
    command("python3", "scripts/cli-e2e.py", binary)
    command(binary, "--help")
    for directory in ["cddl/rfc-std", "cddl/vectors/rfc", "cddl/vectors/project/map-key"]:
        command(binary, "lint", "--strict", directory)
    command("bash", "scripts/test-vectors.sh", env = {"CBORK": binary})
    command("bash", "scripts/render-roundtrip-all.sh", env = {"CBORK_BIN": binary})

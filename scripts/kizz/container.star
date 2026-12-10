load("common.star", "command")

def run_dev_kizz(*args):
    settings = env.read(".env") if fs.exists(".env") else {}
    if env.caller("SAKURA_DEV_WORKSPACE", settings.get("SAKURA_DEV_WORKSPACE")) == "1":
        env.inherit("CARGO_HOME", "RUSTUP_HOME", "RUSTUP_TOOLCHAIN", "CARGO_BUILD_JOBS", "SDKROOT")
        command(
            "kizz", args,
            env = {"KIZZ_CACHE_DIR": nested_cache_dir(), "SAKURA_DEV_WORKSPACE": "1"}, untraced = True,
        )
        return

    env.inherit(
        "XDG_RUNTIME_DIR", "XDG_DATA_HOME", "DBUS_SESSION_BUS_ADDRESS",
        "CONTAINER_HOST", "CONTAINER_CONNECTION", "DOCKER_HOST",
    )
    runtime = env.caller("CONTAINER_RUNTIME", settings.get("CONTAINER_RUNTIME", "podman"))
    image = env.caller("DEVTOOLS_IMAGE", settings.get("DEVTOOLS_IMAGE", "sakura-dev-tools:latest"))
    command(
        runtime, "run", "--rm", "--hostname", "cbork-kizz",
        "-v", task.dir + ":/repo:rw", "-w", "/repo",
        "-e", "KIZZ_CACHE_DIR=/repo/.cache/kizz/container",
        "-e", "SAKURA_DEV_WORKSPACE=1",
        image, "kizz", args, untraced = True,
    )

def nested_cache_dir():
    # A nested build in the current workspace needs a different cache lock.
    cache = env.caller("KIZZ_CACHE_DIR")
    if not cache:
        cache_home = env.caller("XDG_CACHE_HOME", "")
        if not cache_home.startswith("/"):
            cache_home = env.caller("HOME") + "/.cache"
        cache = cache_home + "/kizz"

    return cache + "/fix-ci"

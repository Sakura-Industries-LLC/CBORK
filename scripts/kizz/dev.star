load("stdlib.star", "container_kizz", "nested_kizz")

# Run kizz with `args` in the Sakura development environment.
def run_dev_kizz(*args):
    settings = env.read(".env") if fs.exists(".env") else {}
    env.inherit("PATH", "HOME", "TMPDIR", "XDG_CACHE_HOME", "XDG_CONFIG_HOME")
    if env.caller("SAKURA_DEV_WORKSPACE", settings.get("SAKURA_DEV_WORKSPACE")) == "1":
        env.inherit("CARGO_HOME", "RUSTUP_HOME", "RUSTUP_TOOLCHAIN", "CARGO_BUILD_JOBS", "SDKROOT")
        # The nested kizz fetches the pinned standard library with Git, and a Git configuration
        # may rewrite its HTTPS URL to SSH, which needs the agent.
        env.inherit("SSH_AUTH_SOCK", "GIT_SSH_COMMAND", "GIT_CONFIG_GLOBAL")
        nested_kizz(args, subdir = "fix-ci", env = {"SAKURA_DEV_WORKSPACE": "1"})
        return

    env.inherit(
        "XDG_RUNTIME_DIR", "XDG_DATA_HOME", "DBUS_SESSION_BUS_ADDRESS",
        "CONTAINER_HOST", "CONTAINER_CONNECTION", "DOCKER_HOST",
    )
    container_kizz(
        env.caller("DEVTOOLS_IMAGE", settings.get("DEVTOOLS_IMAGE", "sakura-dev-tools:latest")),
        args,
        runtime = env.caller("CONTAINER_RUNTIME", settings.get("CONTAINER_RUNTIME", "podman")),
        hostname = "cbork-kizz",
        environment = {"SAKURA_DEV_WORKSPACE": "1"},
    )

# Copyright (c) 2026 Sakura Industries LLC.
#
# SPDX-License-Identifier: AGPL-3.0-only

"""Manage the tag that triggers CBORK's GitHub release workflow."""


def release_ref():
    env.inherit(
        "PATH", "HOME", "XDG_CONFIG_HOME", "CARGO_HOME", "RUSTUP_HOME",
        "RUSTUP_TOOLCHAIN", "SSH_AUTH_SOCK", "GIT_SSH", "GIT_SSH_COMMAND",
        "GIT_ASKPASS", "SSH_ASKPASS", "GPG_TTY",
        "HTTPS_PROXY", "HTTP_PROXY", "ALL_PROXY", "NO_PROXY",
    )
    metadata = run("cargo", "metadata", "--no-deps", "--format-version", "1", "--locked", expect = [0])
    for package in json.decode(metadata.stdout)["packages"]:
        if package["name"] == "cbork":
            return "refs/tags/v" + package["version"]
    fail("Cargo metadata did not include the cbork package")


def local_oid(ref):
    result = run("git", "rev-parse", "--verify", "--quiet", ref, expect = [0, 1])
    return result.stdout.strip() if result.rc == 0 else None


def publish_tag():
    ref = release_ref()
    if run("git", "status", "--porcelain", "--untracked-files=no", expect = [0]).stdout:
        fail("Commit tracked changes before releasing " + ref)

    head = local_oid("HEAD")
    if head == None:
        fail("No committed checkout to release")
    if local_oid(ref) == None:
        run("git", "tag", ref[len("refs/tags/"):], head, stream = True, expect = [0])
    elif local_oid(ref + "^{commit}") != head:
        fail(ref + " points to another commit")

    run("git", "push", "--no-follow-tags", "origin", ref + ":" + ref, network = True, stream = True, expect = [0])


def remove_tag():
    ref = release_ref()
    local = local_oid(ref)
    remote = run("git", "ls-remote", "--refs", "--exit-code", "origin", ref, network = True, expect = [0, 2])
    if remote.rc == 0:
        oid = remote.stdout.split("\t", 1)[0]
        if local != None and local != oid:
            fail("Local and remote tags differ for " + ref)
        run(
            "git", "push", "--no-follow-tags", "--force-with-lease=" + ref + ":" + oid,
            "origin", ":" + ref, network = True, stream = True, expect = [0],
        )
    if local != None:
        run("git", "update-ref", "-d", ref, local, expect = [0])

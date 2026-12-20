# Copyright (c) 2026 Sakura Industries LLC.
#
# SPDX-License-Identifier: AGPL-3.0-only

"""Manage the tag that triggers CBORK's GitHub release workflow."""

load("stdlib.star", "crate_version", "github_release", "github_unrelease", "ssh_agent_sockets")

# `origin` is reached over SSH, on port 22 or through `ssh.github.com`, or over HTTPS.
GITHUB = ["TCP:github.com:22", "TCP:ssh.github.com:443", "github.com"]

def release_version():
    env.inherit(
        "PATH", "HOME", "XDG_CONFIG_HOME", "CARGO_HOME", "RUSTUP_HOME",
        "RUSTUP_TOOLCHAIN", "SSH_AUTH_SOCK", "GIT_SSH", "GIT_SSH_COMMAND",
        "GIT_ASKPASS", "SSH_ASKPASS", "GPG_TTY",
        "HTTPS_PROXY", "HTTP_PROXY", "ALL_PROXY", "NO_PROXY",
    )
    return crate_version("cbork", locked = True)

def publish_tag():
    github_release(release_version(), network = GITHUB, sockets = ssh_agent_sockets())

def remove_tag():
    github_unrelease(release_version(), network = GITHUB, sockets = ssh_agent_sockets())

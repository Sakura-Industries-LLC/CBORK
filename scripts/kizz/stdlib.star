# Copyright (c) 2026 Sakura Industries LLC.
#
# SPDX-License-Identifier: AGPL-3.0-only

"""The parts of kizz's standard library that CBORK's build uses, in one place.

Every task and module loads these names from here, so the source of the standard library is named once.
"""

load("git+https://github.com/Sakura-Industries-LLC/kizz.git//stdlib/language/python.star?ref=v0.1.1-01", _python_run = "python_run")
load(
    "git+https://github.com/Sakura-Industries-LLC/kizz.git//stdlib/language/rust.star?ref=v0.1.1-01",
    _CRATES_IO = "CRATES_IO",
    _cargo = "cargo",
    _cargo_ignores = "cargo_ignores",
    _cargo_registry_ignores = "cargo_registry_ignores",
    _crate_version = "crate_version",
)
load("git+https://github.com/Sakura-Industries-LLC/kizz.git//stdlib/os/linux.star?ref=v0.1.1-01", _ssh_agent_sockets = "ssh_agent_sockets")
load("git+https://github.com/Sakura-Industries-LLC/kizz.git//stdlib/service/github.star?ref=v0.1.1-01", _github_release = "github_release", _github_unrelease = "github_unrelease")
load("git+https://github.com/Sakura-Industries-LLC/kizz.git//stdlib/tool/kizz.star?ref=v0.1.1-01", _container_kizz = "container_kizz", _nested_kizz = "nested_kizz")
load("git+https://github.com/Sakura-Industries-LLC/kizz.git//stdlib/tool/mise.star?ref=v0.1.1-01", _mise_pins = "mise_pins")

CRATES_IO = _CRATES_IO
cargo = _cargo
cargo_ignores = _cargo_ignores
cargo_registry_ignores = _cargo_registry_ignores
container_kizz = _container_kizz
crate_version = _crate_version
github_release = _github_release
github_unrelease = _github_unrelease
mise_pins = _mise_pins
nested_kizz = _nested_kizz
python_run = _python_run
ssh_agent_sockets = _ssh_agent_sockets

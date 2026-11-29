#!/usr/bin/env python3
"""Check or fix repository tool pins against the development image."""

import argparse
import json
import os
import re
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
IMAGE_MISE = Path("/toolchain/mise.toml")
STRING = r'''(?:"(?:[^"\\\n]|\\.)*"|'[^'\n]*')'''
ASSIGNMENT = re.compile(rf"^[ \t]*(?P<key>{STRING}|[\w-]+)[ \t]*=[ \t]*(?P<value>.*)$")
INLINE_VERSION = re.compile(rf"(?:^|[,{{])[ \t]*version[ \t]*=[ \t]*(?P<pin>{STRING})")


def pin(value: object) -> str:
    """Extract the version without copying backend options from the image."""
    if isinstance(value, dict):
        value = value.get("version")
    if not isinstance(value, str):
        raise ValueError("expected a version string or a table with a version string")
    return value


def rewrite(source: str, patches: dict[str, tuple[str, str]]) -> str:
    """Edit only the version literals in the repository's flat [tools] table."""
    pending = dict(patches)
    lines = source.splitlines(keepends=True)
    in_tools = False
    for index, line in enumerate(lines):
        if line.lstrip().startswith("["):
            in_tools = line.split("#", 1)[0].strip() == "[tools]"
        if not in_tools or not (entry := ASSIGNMENT.match(line)):
            continue
        name = next(iter(tomllib.loads(f'{entry["key"]} = 0')))
        if name not in pending:
            continue
        old, new = pending[name]
        value = entry["value"]
        if value.startswith("{"):
            match = INLINE_VERSION.search(value)
            span = match.span("pin") if match else None
        else:
            match = re.match(STRING, value)
            span = match.span() if match else None
        if span is None:
            continue
        start, end = (entry.start("value") + offset for offset in span)
        if tomllib.loads(f"v = {line[start:end]}")["v"] == old:
            lines[index] = line[:start] + json.dumps(new, ensure_ascii=False) + line[end:]
            del pending[name]
    if pending:
        raise ValueError(f"cannot safely rewrite versions for: {', '.join(pending)}")
    return "".join(lines)


def sync(repo: Path, image: Path, *, fix: bool) -> int:
    """Report every mismatch and unvendored tool before returning a status."""
    source = repo.read_text(encoding="utf-8")
    config = tomllib.loads(source)
    tools = config["tools"]
    image_tools = tomllib.loads(image.read_text(encoding="utf-8"))["tools"]
    patches = {}
    errors = False
    for name, value in tools.items():
        if name not in image_tools:
            print(f"{name}: tool is not vendored in the development environment", file=sys.stderr)
            errors = True
            continue
        try:
            actual, expected = pin(value), pin(image_tools[name])
        except ValueError as exc:
            print(f"{name}: {exc}", file=sys.stderr)
            errors = True
            continue
        if actual != expected:
            print(f"{name}: repository pins {actual}; development image pins {expected}", file=sys.stderr)
            patches[name] = (actual, expected)
    if fix and patches:
        updated = rewrite(source, patches)
        for name, (_, expected) in patches.items():
            if isinstance(tools[name], dict):
                tools[name]["version"] = expected
            else:
                tools[name] = expected
        if tomllib.loads(updated) != config:
            raise ValueError("version rewrite would change unrelated TOML settings")
        repo.write_text(updated, encoding="utf-8")
    return int(errors or (bool(patches) and not fix))


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("check", "fix"))
    args = parser.parse_args()
    in_container = os.getenv("SAKURA_DEV_WORKSPACE") == "1" or any(
        Path(marker).exists() for marker in ("/.dockerenv", "/run/.containerenv")
    )
    if not in_container or not IMAGE_MISE.is_file():
        return 0
    try:
        return sync(ROOT / "mise.toml", IMAGE_MISE, fix=args.mode == "fix")
    except (OSError, KeyError, ValueError) as exc:
        print(f"Cannot sync mise pins: {exc}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())

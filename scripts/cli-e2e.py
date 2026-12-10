# Copyright (c) 2026 Sakura Industries LLC.
# SPDX-License-Identifier: AGPL-3.0-only

"""Exercise CLI regressions against the already-built native binary."""

import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

binary = str(Path(sys.argv[1]).resolve())
root = Path(__file__).resolve().parent.parent
fixtures = root / "scripts/fixtures/cli-e2e"


def run(*args):
    result = subprocess.run([binary, *map(str, args)], cwd=root, capture_output=True, text=True)
    return result.returncode, result.stdout, result.stderr


# Resource limits and --fails behavior against stable CBOR vectors.
for fixture, diagnostic in (
    ("brotli-limit", "Brotli resource limit exhausted"),
    ("map-replay-limit", "map replay resource limit exhausted"),
):
    for flags in ((), ("--fails",)):
        code, out, err = run("validate", *flags, fixtures / f"{fixture}.cddl", fixtures / f"{fixture}.cbor")
        assert code != 0 and f"validation inconclusive: {diagnostic}" in out and ": OK" not in out, (code, out, err)

# Generic arguments resolve in the calling scope, not the imported module.
for schema, vector, expected in (
    ("generic-local", "array-uint", True),
    ("generic-local", "array-text", False),
    ("generic-value", "array-uint", True),
    ("generic-value", "array-text", False),
    ("generic-absent", "array-uint", False),
):
    code, out, err = run("validate", fixtures / f"{schema}.cddl", fixtures / f"{vector}.cbor")
    assert (code == 0) == expected, (schema, vector, code, out, err)

for vector, matches in (("uint", True), ("true", False)):
    for flags in ((), ("--fails",)):
        code, out, err = run("validate", *flags, fixtures / "uint.cddl", fixtures / f"{vector}.cbor")
        assert (code == 0) == (matches != bool(flags)), (code, out, err)

# Generic groups stay groups, and negative literals and controlled arguments stay values.
for schema, vector, expected in (
    ("cose-sign-generic-headers", "", True),
    ("cose-sign-generic-headers", "-map", False),
    ("cose-sign-generic-headers", "-unprotected", False),
    ("generic-group-array", "-none", True),
    ("generic-group-array", "-two", True),
    ("generic-group-array", "-odd", False),
    ("generic-group-array", "-map", False),
    ("generic-group-map", "-name", True),
    ("generic-group-map", "-note", True),
    ("generic-group-map", "-uint-name", False),
    ("generic-group-map", "-missing", False),
    ("generic-group-choice", "-uint", True),
    ("generic-group-choice", "-text", True),
    ("generic-group-choice", "-mixed", False),
    ("generic-group-nested", "-full", True),
    ("generic-group-nested", "-short", False),
    ("generic-group-enum", "-red", True),
    ("generic-group-enum", "-green", True),
    ("generic-group-enum", "-other", False),
    ("generic-group-import", "-match", True),
    ("generic-group-import", "-uint-only", False),
    ("group-choice-array", "-a", True),
    ("group-choice-array", "-b", True),
    ("group-choice-array", "-other", False),
    ("group-choice-array", "-both", False),
    ("group-choice-array-generic", "-b", True),
    ("group-choice-array-generic", "-both", False),
    ("group-choice-array-generic", "-other", False),
    ("group-choice-nested", "-a", True),
    ("group-choice-nested", "-b", True),
    ("group-choice-nested", "-c", True),
    ("group-choice-nested", "-other", False),
    ("group-choice-nested-array", "-a", True),
    ("group-choice-nested-array", "-c", True),
    ("group-choice-nested-array", "-other", False),
    ("group-choice-nested-array", "-two", False),
    ("group-choice-inline", "-base", True),
    ("group-choice-inline", "-added", True),
    ("group-choice-inline", "-other", False),
    ("generic-arg-control", "-two", True),
    ("generic-arg-control", "-one", False),
    ("negative-literal", "-match", True),
    ("negative-literal", "-wrong-value", False),
    ("negative-literal", "-positive", False),
):
    code, out, err = run("validate", fixtures / f"{schema}.cddl", fixtures / f"{schema}{vector}.cbor")
    assert (code == 0) == expected, (schema, vector, code, out, err)

# Compiler-generated group rules have no source to document.
for schema in ("doc-generic-group-lib", "doc-generic-group-import"):
    code, out, err = run("lint", "--doc", "--doc-internal=yes", fixtures / f"{schema}.cddl", "--no-banner")
    assert code == 0 and "E034" not in out + err, (schema, code, out, err)

# A library's own imports survive when the library also fills a socket.
for schema in ("import-chain", "import-chain-socket", "import-chain-plug", "import-chain-used-socket"):
    for vector, expected in (("match", True), ("scalar", False)):
        code, out, err = run("validate", fixtures / f"{schema}.cddl", fixtures / f"import-chain-{vector}.cbor")
        assert (code == 0) == expected, (schema, vector, code, out, err)

# A main-schema rule named like a library's private rule leaves the library's imports intact.
for schema in ("private-name-distinct", "private-name-shared"):
    for vector, expected in (("match", True), ("optional", True), ("array", True), ("text-loc", False)):
        code, out, err = run("validate", fixtures / f"{schema}.cddl", fixtures / f"private-name-{vector}.cbor")
        assert (code == 0) == expected, (schema, vector, code, out, err)

# Redefining a rule that an un-namespaced import relies on is a conflict that asks for a namespace.
code, out, err = run("lint", fixtures / "private-name-conflict.cddl", "--no-banner")
assert code != 0 and "E014" in out + err and "under a namespace" in out + err, (code, out, err)
for schema in ("private-name-shared", "private-name-namespaced"):
    code, out, err = run("lint", fixtures / f"{schema}.cddl", "--no-banner")
    assert code == 0 and "E014" not in out + err, (schema, code, out, err)
for vector, expected in (("optional", True), ("five", True), ("array", False)):
    code, out, err = run(
        "validate", fixtures / "private-name-namespaced.cddl", fixtures / f"private-name-{vector}.cbor"
    )
    assert (code == 0) == expected, (vector, code, out, err)

code, out, err = run("lint", "cddl/vectors/project/positive/plain_vs_generic_collision_unreferenced_generic.cddl")
assert code == 0, (code, out, err)
code, out, err = run("lint", "--strict", "cddl/vectors/project/semantic-errors/import_non_library_warns.cddl")
assert code != 0, (code, out, err)

# Documentation fixture diagnostics and recursive summaries.
for rel, present, absent in [
    ("positive/doc_lint/doc_exported_definition_with_h3.cddl", [], ["E030", "E031", "E032", "E033"]),
    ("negative/doc_lint/doc_exported_missing_docs.cddl", ["E032", "`location-references`"], []),
    ("negative/doc_lint/doc_exported_generic_missing_param.cddl", ["E033", "`key`"], []),
    ("negative/doc_lint/doc_file_missing_h1.cddl", ["E030"], []),
    ("negative/doc_lint/doc_definition_h2_heading.cddl", ["E031"], []),
    ("positive/doc_lint/doc_file_with_title.cddl", [], ["E030"]),
    ("positive/doc_lint/doc_with_fenced_cddl_block.cddl", [], []),
    ("negative/doc_lint/trailing_doc_marker_misuse.cddl", ["W030"], []),
    ("negative/doc_lint/trailing_cbork_directive_misuse.cddl", ["W030"], []),
    ("negative/doc_lint/trailing_include_directive_misuse.cddl", ["W030"], []),
]:
    code, out, err = run("lint", "--doc", root / "cddl/vectors/project" / rel, "--no-banner")
    text = out + err
    assert code == 0 and all(s in text for s in present) and all(s not in text for s in absent), (rel, code, text)

for rel, args, expected in [
    ("semantic-errors", ["--recursive", "--summary"], 1),
    ("positive/doc_lint", ["--recursive", "--doc", "--summary"], 0),
]:
    code, out, err = run("lint", *args, "--no-banner", root / "cddl/vectors/project" / rel)
    text = out + err
    assert code == expected and not any(line.startswith("Summary:") for line in text.splitlines()), (code, text)
    assert sum("Recursive lint summary:" in line for line in text.splitlines()) == 1, text

with tempfile.TemporaryDirectory(prefix="cbork-cli-lint-") as tmp:
    directory = Path(tmp)
    schema = directory / "fixture.cddl"
    schema = fixtures / "invalid-syntax.cddl"
    code, out, err = run("lint", schema, "--no-banner")
    assert code != 0, (code, out, err)
    code, out, err = run("--no-fail", "lint", schema, "--no-banner")
    assert code == 0 and "syntax error" in out + err and "expected EOI" in out + err, (code, out, err)
    code, out, err = run("--no-fail", "why", "Z9999", "--no-banner")
    assert code == 0 and "unknown diagnostic code" in out + err, (code, out, err)
    code, out, err = run("why", "Z9999", "--no-banner")
    assert code != 0, (code, out, err)
    dest = directory / "skills"
    code, out, err = run("agent-skills", "--check", dest, "--no-banner")
    assert code != 0 and ("differ" in out + err or "false" in out + err), (code, out, err)
    code, out, err = run("--no-fail", "agent-skills", "--check", dest, "--no-banner")
    assert code == 0, (code, out, err)
    for args in (["agent-skills", dest], ["agent-skills", "--check", dest], ["agent-skills", "--overwrite", dest]):
        code, out, err = run(*args, "--no-banner")
        assert code == 0, (code, out, err)

# Fix mode: writes, no-op stability, preservation, and fresh diagnostics.
with tempfile.TemporaryDirectory(prefix="cbork-cli-doc-fix-") as tmp:
    directory = Path(tmp)
    config = directory / ".rumdl.toml"
    config.write_text('[global]\ndisable = ["MD001", "MD063", "MD013", "MD041"]\n')
    schema = directory / "fixture.cddl"

    def fix():
        code, out, err = run("lint", "--doc", "--fix", schema, "--no-banner")
        return code, out + err

    shutil.copyfile(fixtures / "trailing-whitespace.cddl", schema)
    code, text = fix()
    assert "W035" in text and "E035" not in text, text

    config.write_text('[global]\ndisable = ["all"]\n')
    shutil.copyfile(fixtures / "no-op.cddl", schema)
    source = schema.read_text()
    os.utime(schema, ns=(1_000_000_000, 1_000_000_000))
    before = schema.stat().st_mtime_ns
    code, text = fix()
    assert code == 0 and "W035" not in text and schema.read_text() == source and schema.stat().st_mtime_ns == before, text
    config.write_text('[global]\ndisable = ["MD001", "MD063", "MD013", "MD041"]\n')

    shutil.copyfile(fixtures / "multiple-blocks.cddl", schema)
    code, text = fix()
    modified = schema.read_text()
    assert "W035" in text and "rule_a = 1" in modified and "rule_b = 2" in modified, (text, modified)

    shutil.copyfile(fixtures / "name-registration.cddl", schema)
    code, text = fix()
    modified = schema.read_text()
    assert "W035" in text and "E035" not in text, text
    assert ";! # Name Registration Payload v1\n;!\n;! ## Overview\n;!\n;! This file defines" in modified and "rule = 1" in modified and ";!\n;!\n;!\n" not in modified, modified

    shutil.copyfile(fixtures / "recipient-list.cddl", schema)
    versions = []
    for _ in range(3):
        code, text = fix()
        assert code == 0 and "MD077" not in text, text
        versions.append(schema.read_text())
    assert versions[0] == versions[1] == versions[2], versions
    for s in ["For each recipient: a.", "recipient public key. b.", "X-Wing KEM. c.", "header `-4`. d.", "recipient ciphertext. e."]:
        assert s not in versions[0], versions[0]
    for s in [";!    recipient public key.", ";!    X-Wing KEM."]:
        assert s in versions[0], versions[0]

    shutil.copyfile(fixtures / "generic-docs.cddl", schema)
    code, text = fix()
    assert code == 0 and "W035" in text and "E032" not in text, text

    shutil.copyfile(fixtures / "export-order.cddl", schema)
    code, text = fix()
    modified = schema.read_text()
    assert "W035" in text and all(s in modified for s in ["  name: tstr,", "  count: uint,", ";@ CBORK: Library"]), (text, modified)


for vector, flags, present, absent in (
    ("decode-raw", (), ("h'a1 01 26'",), ()),
    ("decode-map", ("--try-cbor-bstr",), ("<<", ">>", "1: -7"), ("h'a1 01 26'",)),
    ("decode-empty", ("--try-cbor-bstr",), ("h''",), ("<<",)),
    ("decode-invalid", ("--try-cbor-bstr",), ("h'ff ff ff'",), ()),
):
    code, out, err = run("decode", "--no-color", *flags, fixtures / f"{vector}.cbor")
    text = out + err
    assert code == 0 and all(x in text for x in present) and all(x not in text for x in absent), (code, text)

# The optional DNTLS fixture is not distributed with CBORK.
schema = root / "test/dntls-core/doc/dntls-cose-defs.cddl"
vector = root / "test/dntls-core/vectors/mlkem768_public.cbor"
if schema.is_file() and vector.is_file():
    code, out, err = run("--color=never", "validate", "--type=Cose-Public-Key-mlkem768-x25519-dntls",
                         "--detailed", schema, vector)
    text = out + err
    assert code == 0 and all(x in text for x in (": OK", "// ABNF:", "ml-kem-768-x25519-public-key",
                                                "ml-kem-768-public-key", "x25519-public-key")), (code, text)

# `docs` renders one documented file to `<output>/<stem>.md`.
docs_fixtures = root / "crates/cbork/tests/fixtures/docs"
with tempfile.TemporaryDirectory(prefix="cbork-cli-docs-") as tmp:
    output = Path(tmp) / "out"
    code, out, err = run("docs", "--output", output, docs_fixtures / "input/schema.cddl")
    assert code == 0, (code, out, err)
    written = sorted(p.relative_to(output) for p in output.rglob("*") if p.is_file())
    assert written == [Path("schema.md")], written
    expected = (docs_fixtures / "expected/file/schema.md").read_bytes()
    assert (output / "schema.md").read_bytes() == expected, (out, err)

# `docs` on a directory mirrors every discovered `.cddl` file beneath `<output>`.
with tempfile.TemporaryDirectory(prefix="cbork-cli-docs-dir-") as tmp:
    output = Path(tmp) / "out"
    code, out, err = run("docs", "--output", output, docs_fixtures / "input")
    assert code == 0, (code, out, err)
    expected_root = docs_fixtures / "expected/dir"
    written = sorted(p.relative_to(output) for p in output.rglob("*") if p.is_file())
    expected_files = sorted(p.relative_to(expected_root) for p in expected_root.rglob("*") if p.is_file())
    assert written == expected_files, (written, expected_files)
    for rel in expected_files:
        assert (output / rel).read_bytes() == (expected_root / rel).read_bytes(), rel

# `docs --detailed` also writes one `<stem>-<rule>.md` per rule beside each `<stem>.md`.
with tempfile.TemporaryDirectory(prefix="cbork-cli-docs-detailed-") as tmp:
    output = Path(tmp) / "out"
    code, out, err = run("docs", "--detailed", "--output", output, docs_fixtures / "input")
    assert code == 0, (code, out, err)
    expected_root = docs_fixtures / "expected/dir-detailed"
    written = sorted(p.relative_to(output) for p in output.rglob("*") if p.is_file())
    expected_files = sorted(p.relative_to(expected_root) for p in expected_root.rglob("*") if p.is_file())
    assert written == expected_files, (written, expected_files)
    for rel in expected_files:
        assert (output / rel).read_bytes() == (expected_root / rel).read_bytes(), rel

print("CBORK CLI end-to-end checks passed")

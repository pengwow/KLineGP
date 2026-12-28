#!/usr/bin/env python3
"""Tests for scripts/bump_version.py."""

from __future__ import annotations

import importlib.util
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "scripts" / "bump_version.py"

spec = importlib.util.spec_from_file_location("bump_version", SCRIPT)
assert spec and spec.loader
bump_version = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bump_version)


def copy_release_inputs(destination: Path) -> None:
    relative_paths = [
        "Cargo.toml",
        "Cargo.lock",
        "CHANGELOG.md",
        *bump_version.README_FILES,
        *bump_version.DEPENDENCY_PINS,
    ]
    for relative in relative_paths:
        source = ROOT / relative
        target = destination / relative
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(source, target)


def snapshot(root: Path) -> dict[str, bytes]:
    return {
        str(path.relative_to(root)): path.read_bytes()
        for path in sorted(root.rglob("*"))
        if path.is_file()
    }


class SemverTests(unittest.TestCase):
    def test_bump_parts_reset_lower_components(self) -> None:
        self.assertEqual(bump_version.bump_semver("0.1.0", "patch"), "0.1.1")
        self.assertEqual(bump_version.bump_semver("0.1.0", "minor"), "0.2.0")
        self.assertEqual(bump_version.bump_semver("0.1.0", "major"), "1.0.0")
        self.assertEqual(bump_version.bump_semver("1.2.3", "major"), "2.0.0")
        self.assertEqual(bump_version.bump_semver("1.2.3", "minor"), "1.3.0")
        self.assertEqual(bump_version.bump_semver("1.2.3", "patch"), "1.2.4")
        self.assertEqual(bump_version.bump_semver("0.1.0", "keep"), "0.1.0")

    def test_rejects_non_semver_and_unknown_parts(self) -> None:
        for invalid in ("v0.1.0", "0.1", "0.1.0-rc.1", "01.2.3"):
            with self.assertRaises(bump_version.BumpError):
                bump_version.bump_semver(invalid, "patch")
        with self.assertRaises(bump_version.BumpError):
            bump_version.bump_semver("0.1.0", "release")


class ReadmeVersionTests(unittest.TestCase):
    def test_bump_preserves_gpui_references_but_updates_klinegp_versions(self) -> None:
        text = (
            "The current release is `0.3.0`.\n"
            "Install from crates.io (`0.3.0`):\n"
            "klinegp = \"0.3.0\"\n"
            "gpui = \"=0.3.0\"\n"
            "Use `klinegp-core = \"0.3.0\"` alone.\n"
            "The host must use the same `gpui 0.3.0`.\n"
            "This release is tested with GPUI 0.3.0 on macOS arm64.\n"
            "The host must use the same `gpui` version (`=0.3.0`).\n"
            "Historical verification record for `0.3.0`: keep me.\n"
        )
        updated = bump_version.replace_readme_versions(text, "README.md", "0.3.0", "0.4.0")
        self.assertIn("The current release is `0.4.0`.", updated)
        self.assertIn("Install from crates.io (`0.4.0`)", updated)
        self.assertIn('klinegp = "0.4.0"', updated)
        self.assertIn('`klinegp-core = "0.4.0"`', updated)
        self.assertIn('gpui = "=0.3.0"', updated)
        self.assertIn("`gpui 0.3.0`", updated)
        self.assertIn("GPUI 0.3.0 on macOS arm64", updated)
        self.assertIn("`gpui` version (`=0.3.0`)", updated)
        self.assertIn("Historical verification record for `0.3.0`: keep me.", updated)
        self.assertEqual(updated.replace("0.4.0", "0.3.0"), text)


class EndToEndTests(unittest.TestCase):
    def test_bumps_manifests_docs_lock_and_changelog(self) -> None:
        old = bump_version.workspace_version((ROOT / "Cargo.toml").read_text(encoding="utf-8"))
        new = bump_version.bump_semver(old, "minor")
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            copy_release_inputs(root)
            history_lines = [
                line
                for line in (root / "README.md").read_text(encoding="utf-8").splitlines()
                if "verification record" in line
            ]
            notes = root / "notes.md"
            notes.write_text("### Changes\n\n- Add GitHub link. (`abc1234`)\n", encoding="utf-8")
            result = subprocess.run(
                [
                    sys.executable,
                    str(SCRIPT),
                    "minor",
                    "--root",
                    str(root),
                    "--notes-file",
                    str(notes),
                    "--date",
                    "2026-12-23",
                ],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(result.stdout.strip(), new)

            manifest = (root / "Cargo.toml").read_text(encoding="utf-8")
            self.assertEqual(bump_version.workspace_version(manifest), new)
            facade = (root / "crates/klinegp/Cargo.toml").read_text(encoding="utf-8")
            for dependency in ("klinegp-core", "klinegp-gpui"):
                self.assertIn(f'{dependency} = {{ version = "{new}"', facade)
            gpui = (root / "crates/klinegp-gpui/Cargo.toml").read_text(encoding="utf-8")
            self.assertIn(f'klinegp-core = {{ version = "{new}"', gpui)

            readme = (root / "README.md").read_text(encoding="utf-8")
            self.assertIn(f"The current release is `{new}`", readme)
            self.assertIn(f'klinegp = "{new}"', readme)
            self.assertIn(f'`klinegp-core = "{new}"`', readme)
            self.assertIn(f"(`{new}`):", readme)
            self.assertEqual(
                [line for line in readme.splitlines() if "verification record" in line],
                history_lines,
            )
            zh = (root / "README.zh-CN.md").read_text(encoding="utf-8")
            self.assertIn(f"当前发布版本为 `{new}`", zh)
            self.assertIn(f'klinegp = "{new}"', zh)

            changelog = (root / "CHANGELOG.md").read_text(encoding="utf-8")
            self.assertIn(f"## [{new}] - 2026-12-23", changelog)
            self.assertIn("- Add GitHub link. (`abc1234`)", changelog)
            self.assertIn(f"## [{old}] - ", changelog)
            self.assertIn(
                f"[{new}]: https://github.com/pengwow/KLineGP/releases/tag/v{new}",
                changelog,
            )

            lock = (root / "Cargo.lock").read_text(encoding="utf-8")
            for name in bump_version.CRATES:
                self.assertEqual(len(re.findall(rf'name = "{name}"\nversion = "{re.escape(new)}"', lock)), 1)

    def test_dry_run_and_keep_do_not_write(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            copy_release_inputs(root)
            before = snapshot(root)
            notes = root / "notes.md"
            notes.write_text("### Changes\n\n- Dry run note.\n", encoding="utf-8")
            before_with_notes = snapshot(root)
            dry = subprocess.run(
                [sys.executable, str(SCRIPT), "patch", "--root", str(root), "--notes-file", str(notes), "--dry-run"],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(dry.returncode, 0, dry.stderr)
            self.assertEqual(snapshot(root), before_with_notes)
            keep = subprocess.run(
                [sys.executable, str(SCRIPT), "keep", "--root", str(root)],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(keep.returncode, 0, keep.stderr)
            self.assertEqual(keep.stdout.strip(), bump_version.workspace_version(before["Cargo.toml"].decode()))
            self.assertEqual(snapshot(root), before_with_notes)

    def test_bump_requires_notes_and_refuses_inconsistent_pins(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            copy_release_inputs(root)
            before_without_notes = snapshot(root)
            missing = subprocess.run(
                [sys.executable, str(SCRIPT), "patch", "--root", str(root)],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertNotEqual(missing.returncode, 0)
            self.assertIn("notes-file", missing.stderr)
            self.assertEqual(snapshot(root), before_without_notes)

            facade_path = root / "crates/klinegp/Cargo.toml"
            original = facade_path.read_text(encoding="utf-8")
            facade_path.write_text(
                original.replace('klinegp-core = { version = "', 'klinegp-core = { version = "9.9.9', 1),
                encoding="utf-8",
            )
            with self.assertRaises(bump_version.BumpError):
                bump_version.replace_dependency_pins(
                    facade_path.read_text(encoding="utf-8"),
                    "crates/klinegp/Cargo.toml",
                    {"klinegp-core", "klinegp-gpui"},
                    bump_version.workspace_version(original),
                    "9.9.9",
                )

    def test_unhandled_readme_version_aborts_without_writing(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            copy_release_inputs(root)
            old = bump_version.workspace_version((root / "Cargo.toml").read_text(encoding="utf-8"))
            new = bump_version.bump_semver(old, "patch")
            path = root / "README.md"
            path.write_text(
                path.read_text(encoding="utf-8") + f"\nplain {old} mention\n",
                encoding="utf-8",
            )
            with self.assertRaises(bump_version.BumpError):
                bump_version.replace_readme_versions(
                    path.read_text(encoding="utf-8"), "README.md", old, new
                )


if __name__ == "__main__":
    unittest.main()

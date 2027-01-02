#!/usr/bin/env python3
"""Tests for scripts/bump_version.py."""

from __future__ import annotations

import importlib.util
import json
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
    write_stub_ai_assets(destination)


def write_stub_ai_assets(destination: Path, body: str | None = None) -> Path:
    target = destination / "docs/site/scripts/ai-assets.mjs"
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_text(body if body is not None else STUB_AI_ASSETS, encoding="utf-8")
    return target


STUB_AI_ASSETS = """import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";

export function syncSkillReferences({ siteDir }) {
  if (typeof siteDir !== "string" || !siteDir.endsWith("docs/site")) {
    throw new Error("syncSkillReferences expects { siteDir: <.../docs/site> }");
  }
  const refsDir = join(siteDir, "skills", "klinegp", "references");
  mkdirSync(refsDir, { recursive: true });
  writeFileSync(
    join(refsDir, "stub-sync.json"),
    JSON.stringify({ siteDir, matchesCwd: siteDir === process.cwd() })
  );
}
"""


def write_minimal_docs_inputs(root: Path, version: str = "0.3.0") -> Path:
    guide_dir = root / "docs/site/zh/guide"
    guide_dir.mkdir(parents=True, exist_ok=True)
    for name in bump_version.DOCS_PIN_GUIDES:
        extra = ""
        if name == "migration.md":
            extra = ("\n填充行\n" * 25) + "\n## 历史\n\n- `0.3.0` 历史段不改\n"
        (guide_dir / name).write_text(
            f"# 标题\n\n`{version}` 当前版本\n\ngpui = \"=0.3.0\"\nklinegp = \"{version}\"\n"
            + (
                f"klinegp-core = \"{version}\"\n"
                if name == "getting-started.md"
                else ""
            )
            + extra,
            encoding="utf-8",
        )
    skill_path = root / "docs/site/skills/klinegp/SKILL.md"
    skill_path.parent.mkdir(parents=True, exist_ok=True)
    skill_path.write_text(
        f"- KLineGP version: `{version}`\n"
        f"- Documentation and references describe version `{version}`; see migration.\n"
        f"klinegp = \"{version}\"\ngpui = \"=0.3.0\"\n",
        encoding="utf-8",
    )
    return guide_dir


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


def version_section(text: str, version: str) -> str:
    """Return the release section whose heading names ``version``."""
    match = re.search(
        rf"(?ms)^## [^\n]*{re.escape(version)}[^\n]*\n.*?(?=^## |\Z)", text
    )
    if match is None:
        raise AssertionError(f"no release section for {version}")
    return match.group(0)


class ConsecutiveReleaseBumpTests(unittest.TestCase):
    @staticmethod
    def bump_versions() -> tuple[str, str, str]:
        old = bump_version.workspace_version(
            (ROOT / "Cargo.toml").read_text(encoding="utf-8")
        )
        middle = bump_version.bump_semver(old, "minor")
        new = bump_version.bump_semver(middle, "minor")
        return old, middle, new

    def test_consecutive_readme_bumps_succeed_for_every_readme(self) -> None:
        old, middle, new = self.bump_versions()
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for relative in bump_version.README_FILES:
                target = root / relative
                target.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(ROOT / relative, target)
            for relative in bump_version.README_FILES:
                path = root / relative
                first = bump_version.replace_readme_versions(
                    path.read_text(encoding="utf-8"), relative, old, middle
                )
                second = bump_version.replace_readme_versions(
                    first, relative, middle, new
                )
                self.assertIn(new, second)
                for line in second.splitlines():
                    if bump_version._is_history_line(line):
                        continue
                    self.assertNotIn(middle, line, f"{relative}: {line}")

    def test_migration_release_history_is_not_rewritten_by_later_bumps(self) -> None:
        old, middle, new = self.bump_versions()
        relative_paths = ["docs/site/guide/migration.md"] + [
            f"docs/site/{locale}/guide/migration.md"
            for locale in bump_version.DOCS_LOCALE_DIRS
            if locale
        ]
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            paths = []
            for relative in relative_paths:
                target = root / relative
                target.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(ROOT / relative, target)
                paths.append(target)
            originals = {
                path: version_section(path.read_text(encoding="utf-8"), "0.10.0")
                for path in paths
            }

            first = bump_version.docs_version_updates(root, old, middle)
            for path in paths:
                self.assertIn(path, first)
                path.write_text(first[path], encoding="utf-8")
                self.assertEqual(
                    version_section(first[path], "0.10.0"),
                    originals[path],
                    f"{path}: 0.10.0 history rewritten by {old} -> {middle}",
                )

            second = bump_version.docs_version_updates(root, middle, new)
            for path in paths:
                section = version_section(second[path], "0.10.0")
                self.assertNotIn('klinegp-agg = "', section)
                self.assertEqual(
                    section,
                    originals[path],
                    f"{path}: 0.10.0 history rewritten by {middle} -> {new}",
                )


class PinReplacementTests(unittest.TestCase):
    def test_replace_klinegp_pins_covers_facade_core_and_agg_only(self) -> None:
        text = (
            'klinegp = "0.9.0"\n'
            'klinegp-core = "0.9.0"\n'
            'klinegp-agg = "0.9.0"\n'
            'klinegp-tui = "0.9.0"\n'
            'klinegp-cli = "0.9.0"\n'
        )
        updated = bump_version.replace_klinegp_pins(text, "0.10.0")
        self.assertIn('klinegp = "0.10.0"', updated)
        self.assertIn('klinegp-core = "0.10.0"', updated)
        self.assertIn('klinegp-agg = "0.10.0"', updated)
        self.assertIn('klinegp-tui = "0.9.0"', updated)
        self.assertIn('klinegp-cli = "0.9.0"', updated)


class DocsPinGuideTests(unittest.TestCase):
    def test_docs_version_updates_aggregation_pin(self) -> None:
        old = bump_version.workspace_version(
            (ROOT / "Cargo.toml").read_text(encoding="utf-8")
        )
        new = bump_version.bump_semver(old, "minor")
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            path = root / "docs/site/guide/aggregation.md"
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(
                "# Tick aggregation\n\n"
                f'klinegp = "{old}"\n'
                f'klinegp-core = "{old}"\n'
                f'klinegp-agg = "{old}"\n',
                encoding="utf-8",
            )
            updates = bump_version.docs_version_updates(root, old, new)
            self.assertIn(path, updates)
            updated = updates[path]
            self.assertIn(f'klinegp-agg = "{new}"', updated)
            self.assertIn(f'klinegp-core = "{new}"', updated)
            self.assertIn(f'klinegp = "{new}"', updated)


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
            for manifest, dependencies in bump_version.DEPENDENCY_PINS.items():
                text = (root / manifest).read_text(encoding="utf-8")
                for dependency in dependencies:
                    self.assertIn(
                        f'{dependency} = {{ version = "{new}"',
                        text,
                        f"{manifest}: {dependency} pin not bumped",
                    )

            readme = (root / "README.md").read_text(encoding="utf-8")
            self.assertIn(f"The current release is `{new}`", readme)
            self.assertIn(f'klinegp = "{new}"', readme)
            self.assertIn(f'`klinegp-core = "{new}"`', readme)
            self.assertIn(f'klinegp-tui = {{ version = "{new}"', readme)
            self.assertIn(f"(`{new}`):", readme)
            self.assertEqual(
                [line for line in readme.splitlines() if "verification record" in line],
                history_lines,
            )
            zh = (root / "README.zh-CN.md").read_text(encoding="utf-8")
            self.assertIn(f"当前发布版本为 `{new}`", zh)
            self.assertIn(f'klinegp = "{new}"', zh)
            self.assertIn(f'klinegp-tui = {{ version = "{new}"', zh)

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


class ChangelogAndDocsGuardTests(unittest.TestCase):
    def test_repository_changelog_has_no_unreleased_blocks(self) -> None:
        changelog = (ROOT / "CHANGELOG.md").read_text(encoding="utf-8")
        self.assertIsNone(re.search(r"(?m)^## \[Unreleased\]", changelog))
        first_heading = re.search(r"(?m)^## \[", changelog)
        self.assertIsNotNone(first_heading)
        self.assertRegex(changelog[first_heading.start() :], r"^## \[\d+\.\d+\.\d+\] - ")

    def test_insert_changelog_rejects_unreleased_sections(self) -> None:
        changelog = (
            "# Changelog\n\n## [Unreleased]\n\n- pending\n\n## [0.3.0] - 2026-12-28\n"
        )
        with self.assertRaises(bump_version.BumpError):
            bump_version.insert_changelog_section(
                changelog, "0.3.0", "0.4.0", "2026-12-29", "### Changes\n\n- x\n"
            )

    def test_docs_pins_and_skill_update_keep_gpui_and_history(self) -> None:
        old = bump_version.workspace_version(
            (ROOT / "Cargo.toml").read_text(encoding="utf-8")
        )
        new = bump_version.bump_semver(old, "minor")
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            copy_release_inputs(root)
            notes = root / "notes.md"
            notes.write_text("### Changes\n\n- Docs sync. (`abc1234`)\n", encoding="utf-8")
            guide_dir = write_minimal_docs_inputs(root, old)
            skill_path = root / "docs/site/skills/klinegp/SKILL.md"

            bump_version.apply_bump(
                root,
                "minor",
                date="2026-12-29",
                notes=notes.read_text(encoding="utf-8"),
                dry_run=False,
            )

            for name in bump_version.DOCS_PIN_GUIDES:
                text = (guide_dir / name).read_text(encoding="utf-8")
                self.assertIn(f'klinegp = "{new}"', text)
                self.assertIn('gpui = "=0.3.0"', text)
            self.assertIn(f"klinegp-core = \"{new}\"", (guide_dir / "getting-started.md").read_text(encoding="utf-8"))
            migration = (guide_dir / "migration.md").read_text(encoding="utf-8")
            self.assertIn(f"`{new}` 当前版本", migration)
            # 第 26 行之后的历史段保留旧版本说明。
            self.assertIn("`0.3.0` 历史段不改", migration)
            skill = skill_path.read_text(encoding="utf-8")
            self.assertIn(f"- KLineGP version: `{new}`", skill)
            self.assertIn(f"describe version `{new}`", skill)
            self.assertNotIn(f"`{old}`", skill)
            self.assertIn(f'klinegp = "{new}"', skill)
            self.assertIn('gpui = "=0.3.0"', skill)

    def test_node_sync_receives_site_dir_and_cwd(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            copy_release_inputs(root)
            notes = "### Changes\n\n- Sync refs.\n"
            bump_version.apply_bump(
                root.resolve(), "patch", date="2026-12-29", notes=notes, dry_run=False
            )
            marker = root / "docs/site/skills/klinegp/references/stub-sync.json"
            self.assertTrue(marker.is_file(), "node sync branch must run and produce marker")
            payload = json.loads(marker.read_text(encoding="utf-8"))
            self.assertTrue(payload["matchesCwd"])
            self.assertTrue(payload["siteDir"].endswith("docs/site"))

    def test_node_sync_failure_rolls_back_all_files(self) -> None:
        failing_stub = """import { writeFileSync } from "node:fs";
import { join } from "node:path";

export function syncSkillReferences({ siteDir }) {
  const refsDir = join(siteDir, "skills", "klinegp", "references");
  writeFileSync(join(refsDir, "existing.md"), "corrupted references\\n");
  writeFileSync(join(refsDir, "partial-new.md"), "partial file\\n");
  throw new Error("simulated sync failure");
}
"""
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            copy_release_inputs(root)
            write_minimal_docs_inputs(root)
            existing_ref = root / "docs/site/skills/klinegp/references/existing.md"
            existing_ref.parent.mkdir(parents=True, exist_ok=True)
            existing_ref.write_text("original references\n", encoding="utf-8")
            write_stub_ai_assets(root, failing_stub)
            notes = root / "notes.md"
            notes.write_text("### Changes\n\n- Rollback test.\n", encoding="utf-8")
            before = snapshot(root)

            result = subprocess.run(
                [
                    sys.executable,
                    str(SCRIPT),
                    "minor",
                    "--root",
                    str(root),
                    "--notes-file",
                    str(notes),
                ],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(result.returncode, 1, result.stderr)
            self.assertIn("failed to sync skill references", result.stderr)
            after = snapshot(root)
            diffs = {k for k in before.keys() | after.keys() if before.get(k) != after.get(k)}
            self.assertEqual(diffs, set(), f"rollback left modified files: {sorted(diffs)}")

    def test_missing_ai_assets_module_rolls_back(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            copy_release_inputs(root)
            ai_assets = root / "docs/site/scripts/ai-assets.mjs"
            ai_assets.unlink()
            before = snapshot(root)
            with self.assertRaises(bump_version.BumpError):
                bump_version.apply_bump(
                    root, "patch", date="2026-12-29", notes="### Changes\n\n- x\n", dry_run=False
                )
            self.assertEqual(snapshot(root), before)

    def test_insert_changelog_preserves_changes_and_compatibility_sections(self) -> None:
        body = (
            "### Changes\n\n- feat: add thing (`abc1234`)\n\n"
            "### Compatibility\n\n- `OldType` replaced by `NewType`.\n"
        )
        updated = bump_version.insert_changelog_section(
            "# Changelog\n\n## [0.3.0] - 2026-12-28\n\n- old\n", "0.3.0", "0.4.0", "2026-12-29", body
        )
        self.assertIn("## [0.4.0] - 2026-12-29\n\n" + body, updated)
        self.assertLess(updated.index("### Changes"), updated.index("### Compatibility"))
        self.assertLess(updated.index("### Compatibility"), updated.index("## [0.3.0]"))

    def test_release_workflow_rechecks_docs_after_bump_and_supports_extra_notes(self) -> None:
        text = (ROOT / ".github/workflows/release.yml").read_text(encoding="utf-8")
        self.assertIn("extra_notes:", text)
        self.assertIn("EXTRA_NOTES: ${{ inputs.extra_notes }}", text)
        self.assertIn('printf \'%s\\n\' "$EXTRA_NOTES"', text)

        bump_idx = text.index("- name: Bump workspace version")
        validate_idx = text.index("- name: Validate bumped workspace")
        post_idx = text.index("- name: Docs unit tests after version bump")
        commit_idx = text.index("- name: Commit and tag")
        self.assertTrue(bump_idx < validate_idx < post_idx < commit_idx)
        post_step = text[post_idx:commit_idx]
        self.assertIn("npm run test:unit", post_step)
        self.assertIn("inputs.bump != 'keep'", post_step)

        release_step = text[text.index("- name: Create GitHub Release") :]
        self.assertIn("EXTRA_NOTES", release_step)

    def test_release_workflow_stages_every_bump_target(self) -> None:
        text = (ROOT / ".github/workflows/release.yml").read_text(encoding="utf-8")
        commit_step = text[
            text.index("- name: Commit and tag") : text.index("- name: Package crates")
        ]
        add_command = commit_step[commit_step.index("git add ") : commit_step.index("git commit")]
        staged = {token for token in add_command.split() if token not in {"git", "add", "\\"}}
        targets = {
            "Cargo.toml",
            "Cargo.lock",
            "CHANGELOG.md",
            "docs/site",
            *bump_version.README_FILES,
            *bump_version.DEPENDENCY_PINS,
        }
        self.assertFalse(targets - staged, "release workflow must stage every bump target")

    def test_release_workflow_keep_can_tag_and_publish_an_untagged_version(self) -> None:
        text = (ROOT / ".github/workflows/release.yml").read_text(encoding="utf-8")
        check_step = text[
            text.index("- name: Check release tag") : text.index(
                "- name: Validate bumped workspace"
            )
        ]
        self.assertNotIn("requires the existing tag", check_step)
        tag_step = text[
            text.index("- name: Tag current version") : text.index("- name: Package crates")
        ]
        self.assertIn("if: inputs.bump == 'keep'", tag_step)
        self.assertIn('git config user.name "github-actions[bot]"', tag_step)
        self.assertIn(
            'git config user.email "41898282+github-actions[bot]@users.noreply.github.com"',
            tag_step,
        )
        self.assertLess(tag_step.index("git config user.name"), tag_step.index("git tag -a"))
        self.assertIn("git tag -a", tag_step)
        push_step = text[
            text.index("- name: Push release commit and tag") : text.index(
                "- name: Publish crates"
            )
        ]
        self.assertIn("if: inputs.dry_run == false", push_step)
        self.assertNotIn("inputs.bump != 'keep'", push_step)


class PublishCratesTests(unittest.TestCase):
    def test_publish_script_lists_every_public_crate_in_dependency_order(self) -> None:
        text = (ROOT / "scripts/publish_crates.sh").read_text(encoding="utf-8")
        match = re.search(r"for crate in ([^;\n]+); do", text)
        self.assertIsNotNone(match)
        assert match is not None
        self.assertEqual(
            match.group(1).split(),
            ["klinegp-core", "klinegp-agg", "klinegp-gpui", "klinegp", "klinegp-tui"],
        )

    def test_release_workflow_documents_tui_initial_publish(self) -> None:
        text = (ROOT / ".github/workflows/release.yml").read_text(encoding="utf-8")
        header = text.split("name: Release", 1)[0]
        self.assertIn("klinegp-tui", header)
        self.assertIn("首次发布", header)
        self.assertIn("cargo publish -p klinegp-tui --locked", header)

    def test_release_workflow_documents_agg_initial_publish(self) -> None:
        text = (ROOT / ".github/workflows/release.yml").read_text(encoding="utf-8")
        header = text.split("name: Release", 1)[0]
        self.assertIn("klinegp-agg", header)
        self.assertIn("cargo publish -p klinegp-agg --locked", header)

    def test_release_tooling_registers_klinegp_agg_everywhere(self) -> None:
        self.assertEqual(
            bump_version.CRATES,
            (
                "klinegp-core",
                "klinegp-agg",
                "klinegp-gpui",
                "klinegp",
                "klinegp-tui",
                "klinegp-cli",
            ),
        )
        self.assertEqual(
            bump_version.DEPENDENCY_PINS.get("crates/klinegp-agg/Cargo.toml"),
            {"klinegp-core"},
        )
        self.assertIn("crates/klinegp-agg/README.md", bump_version.README_FILES)
        self.assertIn("aggregation.md", bump_version.DOCS_PIN_GUIDES)
        releasing = (ROOT / "docs/releasing.md").read_text(encoding="utf-8")
        self.assertIn(
            "`klinegp-core`、`klinegp-agg`、`klinegp-gpui`、`klinegp`、`klinegp-tui`",
            releasing,
        )

    def test_workflows_guard_klinegp_agg_feature_tests_and_dependencies(self) -> None:
        for relative in (".github/workflows/ci.yml", ".github/workflows/release.yml"):
            text = (ROOT / relative).read_text(encoding="utf-8")
            self.assertIn("Clippy agg IANA timezone feature", text, relative)
            self.assertIn(
                "cargo clippy -p klinegp-agg --features iana-timezone --all-targets -- -D warnings",
                text,
                relative,
            )
            self.assertIn("Agg IANA timezone feature tests", text, relative)
            self.assertIn(
                "cargo test -p klinegp-agg --features iana-timezone --tests",
                text,
                relative,
            )
            self.assertIn("klinegp-agg must only depend on klinegp-core", text, relative)
            self.assertIn("default klinegp-agg must not depend on jiff", text, relative)
            self.assertIn(
                "cargo tree -p klinegp-agg --edges normal --depth 1",
                text,
                relative,
            )

    def test_release_workflow_runs_on_linux_with_ci_dependencies(self) -> None:
        text = (ROOT / ".github/workflows/release.yml").read_text(encoding="utf-8")
        self.assertIn("runs-on: ubuntu-latest", text)
        install = text[
            text.index("- name: Install Linux system dependencies") : text.index(
                "- name: Require main branch"
            )
        ]
        for dependency in (
            "libfontconfig-dev",
            "libwayland-dev",
            "libxkbcommon-dev",
            "libxcb1-dev",
            "libxkbcommon-x11-dev",
            "libx11-xcb-dev",
            "libxcb-randr0-dev",
            "libxcb-xfixes0-dev",
            "libvulkan1",
            "mesa-vulkan-drivers",
        ):
            self.assertIn(dependency, install)


if __name__ == "__main__":
    unittest.main()

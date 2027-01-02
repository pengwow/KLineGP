#!/usr/bin/env python3
"""Bump the KLineGP workspace version in lockstep.

KLineGP workspace crates share one version (the publish list is separate from
the workspace membership). The version lives in
Cargo.toml's [workspace.package] table and is repeated in the internal path
dependency pins, the current-version references in the READMEs, Cargo.lock,
the CHANGELOG, and the docs-site install pins / SKILL version facts.

Usage:
    python3 scripts/bump_version.py patch
    python3 scripts/bump_version.py minor --notes-file /tmp/notes.md
    python3 scripts/bump_version.py keep

Prints the resulting version to stdout; diagnostics go to stderr. `keep`
leaves files untouched and is used by the release workflow to resume a
version whose bump was already pushed.
"""

from __future__ import annotations

import argparse
import datetime as dt
import re
import subprocess
import sys
from pathlib import Path

REPOSITORY_URL = "https://github.com/pengwow/KLineGP"
CRATES = (
    "klinegp-core",
    "klinegp-agg",
    "klinegp-gpui",
    "klinegp",
    "klinegp-tui",
    "klinegp-cli",
)
DEPENDENCY_PINS = {
    "crates/klinegp-agg/Cargo.toml": {"klinegp-core"},
    "crates/klinegp-gpui/Cargo.toml": {"klinegp-core"},
    "crates/klinegp/Cargo.toml": {"klinegp-core", "klinegp-gpui"},
    "crates/klinegp-tui/Cargo.toml": {"klinegp-core"},
    "crates/klinegp-cli/Cargo.toml": {
        "klinegp-core",
        "klinegp-tui",
    },
}
README_FILES = (
    "README.md",
    "README.zh-CN.md",
    "crates/klinegp-core/README.md",
    "crates/klinegp-agg/README.md",
    "crates/klinegp-gpui/README.md",
    "crates/klinegp/README.md",
)
SEMVER = re.compile(r"^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$")
DEPENDENCY_PIN = re.compile(
    r'^(?P<name>klinegp(?:-core|-agg|-gpui|-tui|-cli)?) = \{ version = "(?P<version>[^"]+)", path = "[^"]+"(?:, [^}]*)? \}$',
    re.MULTILINE,
)
HISTORY_MARKERS = ("verification record", "验证记录")

# 文档站与 locales.mjs 的目录保持一致；安装 pin 与 SKILL 版本事实随版本递增自动同步。
DOCS_LOCALE_DIRS = ("", "zh", "ja", "ko", "de", "fr", "es", "pt-br")
DOCS_PIN_GUIDES = (
    "getting-started.md",
    "environment.md",
    "faq.md",
    "aggregation.md",
    "migration.md",
)
SKILL_VERSION_LINE_RE = re.compile(r"(?m)^(- KLineGP version: `)[^`]+(`)$")


class BumpError(ValueError):
    """The workspace is not in a state this script can bump safely."""


def bump_semver(version: str, part: str) -> str:
    match = SEMVER.fullmatch(version)
    if match is None:
        raise BumpError(
            f"unsupported workspace version {version!r}; expected MAJOR.MINOR.PATCH"
        )
    if part == "keep":
        return version
    major, minor, patch = (int(group) for group in match.groups())
    if part == "major":
        return f"{major + 1}.0.0"
    if part == "minor":
        return f"{major}.{minor + 1}.0"
    if part == "patch":
        return f"{major}.{minor}.{patch + 1}"
    raise BumpError(f"unsupported bump kind {part!r}")


def _workspace_version_match(manifest: str) -> re.Match[str]:
    section = re.search(
        r"(?ms)^\[workspace\.package\]\n(?P<body>.*?)(?=^\[|\Z)", manifest
    )
    if section is None:
        raise BumpError("Cargo.toml has no [workspace.package] table")
    version = re.compile(r'(?m)^version\s*=\s*"(?P<value>[^"]+)"\s*$').search(
        manifest, section.start("body"), section.end("body")
    )
    if version is None:
        raise BumpError("Cargo.toml [workspace.package] has no version field")
    return version


def workspace_version(manifest: str) -> str:
    return _workspace_version_match(manifest).group("value")


def replace_workspace_version(manifest: str, old: str, new: str) -> str:
    match = _workspace_version_match(manifest)
    if match.group("value") != old:
        raise BumpError(
            f"Cargo.toml version {match.group('value')!r} != expected {old!r}"
        )
    return manifest[: match.start("value")] + new + manifest[match.end("value") :]


def replace_dependency_pins(
    manifest: str, path: str, expected: set[str], old: str, new: str
) -> str:
    found: dict[str, str] = {}
    pieces: list[str] = []
    cursor = 0
    for match in DEPENDENCY_PIN.finditer(manifest):
        name = match.group("name")
        if name in found:
            raise BumpError(f"{path}: duplicate dependency pin for {name}")
        found[name] = match.group("version")
        pieces.append(manifest[cursor : match.start("version")])
        pieces.append(new)
        cursor = match.end("version")
    pieces.append(manifest[cursor:])
    if set(found) != expected:
        raise BumpError(
            f"{path}: internal dependency pins are {sorted(found)}, "
            f"expected {sorted(expected)}"
        )
    wrong = {name: version for name, version in found.items() if version != old}
    if wrong:
        raise BumpError(
            f"{path}: internal dependency pins {wrong} != workspace version {old}"
        )
    return "".join(pieces)


def _is_history_line(line: str) -> bool:
    lowered = line.lower()
    return any(marker.lower() in lowered for marker in HISTORY_MARKERS)


# GPUI is pinned independently of the KLineGP workspace version. When the two
# versions share text (for example KLineGP 0.3.0 with gpui = "=0.3.0"), README
# version bumps must leave every GPUI reference untouched.
GPUI_VERSION_REFERENCES = (
    re.compile(r'(?i)\bgpui\s*=\s*"[^"]*"'),
    re.compile(r'(?i)\bgpui`?\s+`?\d+\.\d+(?:\.\d+)?`?'),
    re.compile(r'(?i)\bgpui`?\s+version\s*\(`?[=^~]?[^`)\s]+`?\)'),
)


def _mask_gpui_version_references(line: str) -> tuple[str, list[str]]:
    protected: list[str] = []

    def mask(match: re.Match[str]) -> str:
        protected.append(match.group(0))
        return f"\x00{len(protected) - 1}\x00"

    masked = line
    for pattern in GPUI_VERSION_REFERENCES:
        masked = pattern.sub(mask, masked)
    return masked, protected


def _restore_gpui_version_references(line: str, protected: list[str]) -> str:
    for index, original in enumerate(protected):
        line = line.replace(f"\x00{index}\x00", original)
    return line


def replace_readme_versions(text: str, path: str, old: str, new: str) -> str:
    lines = text.splitlines(keepends=True)
    changed_lines = 0
    for index, line in enumerate(lines):
        if _is_history_line(line):
            continue
        masked, protected = _mask_gpui_version_references(line)
        updated = masked.replace(f"`{old}`", f"`{new}`").replace(
            f'"{old}"', f'"{new}"'
        )
        if updated != masked:
            changed_lines += 1
            lines[index] = _restore_gpui_version_references(updated, protected)
    if changed_lines == 0:
        raise BumpError(f"{path}: no current-version reference found for {old}")
    updated_text = "".join(lines)
    leftovers = []
    for line in updated_text.splitlines():
        if _is_history_line(line):
            continue
        masked, _ = _mask_gpui_version_references(line)
        if old in masked:
            leftovers.append(line)
    if leftovers:
        raise BumpError(
            f"{path}: unhandled {old} reference: {leftovers[0].strip()[:160]}"
        )
    return updated_text


def insert_changelog_section(
    changelog: str, old: str, new: str, date: str, notes: str
) -> str:
    if re.search(rf"(?m)^## \[{re.escape(old)}\] - ", changelog) is None:
        raise BumpError(f"CHANGELOG.md has no ## [{old}] section")
    if re.search(rf"(?m)^## \[{re.escape(new)}\]", changelog):
        raise BumpError(f"CHANGELOG.md already has a {new} section")
    # 新版本段总是插入到第一个 `## [` 之前；遗留 Unreleased 段会被挤到新版本之后。
    if re.search(r"(?m)^## \[Unreleased\]", changelog):
        raise BumpError(
            "CHANGELOG.md has an Unreleased section; fold its entries into a dated version section before releasing"
        )
    body = notes.strip()
    if not body:
        raise BumpError("release notes are empty")
    first_section = re.search(r"(?m)^## \[", changelog)
    if first_section is None:
        raise BumpError("CHANGELOG.md has no version sections")
    section = f"## [{new}] - {date}\n\n{body}\n\n"
    result = changelog[: first_section.start()] + section + changelog[first_section.start() :]
    if not result.endswith("\n"):
        result += "\n"
    if re.search(rf"(?m)^\[{re.escape(new)}\]:", result):
        raise BumpError(f"CHANGELOG.md already has a link for {new}")
    result += f"[{new}]: {REPOSITORY_URL}/releases/tag/v{new}\n"
    return result


def replace_klinegp_pins(text: str, new: str) -> str:
    # 只匹配 klinegp / klinegp-core / klinegp-agg 依赖声明；不触碰
    # klinegp-tui / klinegp-cli，也绝不触碰 gpui = "=x.y.z"。
    return re.sub(
        r'klinegp(-core|-agg)? = "\d+\.\d+\.\d+"',
        lambda match: f'klinegp{match.group(1) or ""} = "{new}"',
        text,
    )


SKILL_DESC_VERSION_RE = re.compile(r"(Documentation and references describe version `)[^`]+(`)")


def replace_skill_version(text: str, new: str) -> str:
    updated, count = SKILL_VERSION_LINE_RE.subn(
        lambda match: f"{match.group(1)}{new}{match.group(2)}", text
    )
    if count != 1:
        raise BumpError(
            "SKILL.md must contain exactly one '- KLineGP version: `X.Y.Z`' line"
        )
    updated, desc_count = SKILL_DESC_VERSION_RE.subn(
        lambda match: f"{match.group(1)}{new}{match.group(2)}", updated
    )
    if desc_count != 1:
        raise BumpError(
            "SKILL.md must contain one 'Documentation and references describe version `X.Y.Z`' line"
        )
    return replace_klinegp_pins(updated, new)


def replace_migration_current_version(text: str, old: str, new: str) -> str:
    # 前 25 行是「当前版本」事实区；后续版本段是永久历史记录，不能跟着新版本改写。
    lines = text.splitlines(keepends=True)
    head = "".join(lines[:25]).replace(f"`{old}`", f"`{new}`")
    return head + "".join(lines[25:])


def docs_version_updates(root: Path, old: str, new: str) -> dict[Path, str]:
    updates: dict[Path, str] = {}
    for locale_dir in DOCS_LOCALE_DIRS:
        guide_dir = (
            root / "docs/site" / locale_dir / "guide"
            if locale_dir
            else root / "docs/site/guide"
        )
        if not guide_dir.is_dir():
            continue
        for name in DOCS_PIN_GUIDES:
            path = guide_dir / name
            if not path.is_file():
                continue
            text = replace_klinegp_pins(path.read_text(encoding="utf-8"), new)
            if name == "migration.md":
                text = replace_migration_current_version(text, old, new)
            updates[path] = text
    skill_path = root / "docs/site/skills/klinegp/SKILL.md"
    if skill_path.is_file():
        updates[skill_path] = replace_skill_version(
            skill_path.read_text(encoding="utf-8"), new
        )
    return updates


def replace_lock_versions(lock: str, old: str, new: str) -> str:
    for name in CRATES:
        pattern = re.compile(
            rf'(?m)^(\[\[package\]\]\nname = "{re.escape(name)}"\nversion = ")([^"]+)(")'
        )
        matches = list(pattern.finditer(lock))
        if len(matches) != 1:
            raise BumpError(
                f"Cargo.lock: expected exactly one {name} package, found {len(matches)}"
            )
        match = matches[0]
        if match.group(2) != old:
            raise BumpError(f"Cargo.lock: {name} is {match.group(2)}, expected {old}")
        lock = lock[: match.start(2)] + new + lock[match.end(2) :]
    return lock


def apply_bump(
    root: Path, part: str, *, date: str, notes: str | None, dry_run: bool
) -> tuple[str, str, list[str]]:
    manifest_path = root / "Cargo.toml"
    manifest = manifest_path.read_text(encoding="utf-8")
    old = workspace_version(manifest)
    new = bump_semver(old, part)
    if part == "keep":
        return old, old, []
    if notes is None:
        raise BumpError("--notes-file is required for patch/minor/major bumps")
    updates: dict[Path, str] = {}
    updates[manifest_path] = replace_workspace_version(manifest, old, new)
    for rel, expected in DEPENDENCY_PINS.items():
        path = root / rel
        updates[path] = replace_dependency_pins(
            path.read_text(encoding="utf-8"), rel, expected, old, new
        )
    for rel in README_FILES:
        path = root / rel
        updates[path] = replace_readme_versions(
            path.read_text(encoding="utf-8"), rel, old, new
        )
    changelog_path = root / "CHANGELOG.md"
    updates[changelog_path] = insert_changelog_section(
        changelog_path.read_text(encoding="utf-8"), old, new, date, notes
    )
    lock_path = root / "Cargo.lock"
    updates[lock_path] = replace_lock_versions(
        lock_path.read_text(encoding="utf-8"), old, new
    )
    updates.update(docs_version_updates(root, old, new))
    changed = sorted(
        str(path.relative_to(root))
        for path, text in updates.items()
        if text != path.read_text(encoding="utf-8")
    )
    if not dry_run:
        # references 必须从已落盘的更新页面派生，所以先写盘再同步；同步或写盘一旦失败必须完整回滚，
        # 避免本地或 CI 留下半 bump 状态。
        original_bytes = {path: path.read_bytes() for path in updates}
        skill_dir = root / "docs/site/skills/klinegp"
        skill_snapshot = (
            {path: path.read_bytes() for path in skill_dir.rglob("*") if path.is_file()}
            if skill_dir.is_dir()
            else {}
        )
        try:
            for path, text in updates.items():
                path.write_text(text, encoding="utf-8")
            # 直接 import 并调用，避免 macOS /tmp 符号链接导致 build-ai-assets 的 isEntrypoint 判断失效。
            ai_assets = root / "docs/site/scripts/ai-assets.mjs"
            if not ai_assets.is_file():
                raise BumpError(f"missing AI assets module: {ai_assets}")
            module_url = ai_assets.resolve().as_uri()
            sync_code = (
                f'import {{ syncSkillReferences }} from "{module_url}"; '
                "syncSkillReferences({ siteDir: process.cwd() });"
            )
            try:
                subprocess.run(
                    ["node", "--input-type=module", "-e", sync_code],
                    cwd=root / "docs/site",
                    check=True,
                    capture_output=True,
                    text=True,
                )
            except subprocess.CalledProcessError as error:
                detail = (error.stderr or error.stdout or "").strip()
                raise BumpError(
                    f"failed to sync skill references: {detail or error}"
                ) from error
            except OSError as error:
                raise BumpError(f"failed to run node for skill references: {error}") from error
        except Exception:
            for path, data in original_bytes.items():
                path.write_bytes(data)
            if skill_dir.is_dir():
                for existing in skill_dir.rglob("*"):
                    if existing.is_file() and existing not in skill_snapshot:
                        existing.unlink()
            for path, data in skill_snapshot.items():
                path.write_bytes(data)
            raise
    return old, new, changed


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument("bump", choices=("patch", "minor", "major", "keep"))
    parser.add_argument(
        "--root",
        type=Path,
        default=Path(__file__).resolve().parents[1],
        help="repository root (default: this script's parent directory)",
    )
    parser.add_argument(
        "--notes-file",
        type=Path,
        help="markdown body for the new CHANGELOG section (required when bumping)",
    )
    parser.add_argument(
        "--date",
        default=dt.datetime.now(dt.timezone.utc).date().isoformat(),
        help="CHANGELOG date (default: UTC today)",
    )
    parser.add_argument(
        "--dry-run",
        action="store_true",
        help="validate and print the next version without writing files",
    )
    args = parser.parse_args(argv)
    notes = args.notes_file.read_text(encoding="utf-8") if args.notes_file else None
    try:
        old, new, updated = apply_bump(
            args.root.resolve(),
            args.bump,
            date=args.date,
            notes=notes,
            dry_run=args.dry_run,
        )
    except BumpError as error:
        print(f"bump_version: {error}", file=sys.stderr)
        return 1
    if args.bump != "keep":
        verb = "would bump" if args.dry_run else "bumped"
        print(f"{verb} KLineGP {old} -> {new}", file=sys.stderr)
        for path in updated:
            print(f"  {path}", file=sys.stderr)
    print(new)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

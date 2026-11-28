#!/usr/bin/env python3
"""Build cargo-packager-updater latest.json from signed release artifacts."""

from __future__ import annotations

import argparse
import json
import os
import sys
from pathlib import Path
from urllib.parse import quote


def arch_from_name(name: str) -> str | None:
    lower = name.lower()
    if "aarch64" in lower or "arm64" in lower:
        return "aarch64"
    if "x86_64" in lower or "amd64" in lower or "_x64" in lower or "-x64" in lower:
        return "x86_64"
    if "i686" in lower:
        return "i686"
    return None


def updater_kind(name: str) -> tuple[str, str] | None:
    lower = name.lower()
    if lower.endswith(".app.tar.gz"):
        return "macos", "app"
    if lower.endswith(".appimage"):
        return "linux", "appimage"
    if lower.endswith(".exe") and "setup" in lower:
        return "windows", "nsis"
    return None


def infer_arch(name: str, names: list[str], os_name: str) -> str | None:
    if arch := arch_from_name(name):
        return arch
    for other in names:
        kind = updater_kind(other) or (
            ("macos", "dmg") if other.lower().endswith(".dmg") else None
        )
        if kind and kind[0] == os_name:
            if arch := arch_from_name(other):
                return arch
    if os_name == "macos":
        return "aarch64"
    if os_name in {"linux", "windows"}:
        return "x86_64"
    return None


def build_manifest(dist: Path, tag: str, repo: str, notes: str | None, pub_date: str | None) -> dict:
    names = [path.name for path in dist.iterdir() if path.is_file() and not path.name.endswith(".sig")]
    platforms: dict[str, dict[str, str]] = {}
    for name in sorted(names):
        kind = updater_kind(name)
        if kind is None:
            continue
        os_name, fmt = kind
        arch = infer_arch(name, names, os_name)
        if arch is None:
            raise SystemExit(f"could not infer architecture for {name}")
        sig_path = dist / f"{name}.sig"
        if not sig_path.is_file():
            raise SystemExit(f"missing signature {sig_path.name}")
        signature = sig_path.read_text().strip()
        if not signature:
            raise SystemExit(f"empty signature {sig_path.name}")
        key = f"{os_name}-{arch}"
        platforms[key] = {
            "url": f"https://github.com/{repo}/releases/download/{tag}/{quote(name)}",
            "signature": signature,
            "format": fmt,
        }
    if not platforms:
        raise SystemExit("no signed updater artifacts found")
    version = tag[1:] if tag.lower().startswith("v") and len(tag) > 1 else tag
    manifest = {
        "version": version,
        "notes": notes or None,
        "pub_date": pub_date or None,
        "platforms": platforms,
    }
    return manifest


def self_test() -> None:
    import tempfile

    with tempfile.TemporaryDirectory() as tmp:
        dist = Path(tmp)
        (dist / "Ursa_0.5.1_aarch64.app.tar.gz").write_bytes(b"app")
        (dist / "Ursa_0.5.1_aarch64.app.tar.gz.sig").write_text("sig-mac\n")
        (dist / "Ursa_0.5.1_amd64.AppImage").write_bytes(b"img")
        (dist / "Ursa_0.5.1_amd64.AppImage.sig").write_text("sig-linux\n")
        (dist / "Ursa_0.5.1_x64-setup.exe").write_bytes(b"exe")
        (dist / "Ursa_0.5.1_x64-setup.exe.sig").write_text("sig-win\n")
        (dist / "Ursa_0.5.1_amd64.deb").write_bytes(b"deb")
        manifest = build_manifest(dist, "0.5.1", "crwgrant/ursa", "notes", "2026-01-01T00:00:00Z")
        assert set(manifest["platforms"]) == {"macos-aarch64", "linux-x86_64", "windows-x86_64"}
        assert manifest["platforms"]["macos-aarch64"]["format"] == "app"
        assert manifest["platforms"]["linux-x86_64"]["format"] == "appimage"
        assert manifest["platforms"]["windows-x86_64"]["format"] == "nsis"
        assert manifest["version"] == "0.5.1"
        tagged = build_manifest(dist, "v0.5.1", "crwgrant/ursa", None, None)
        assert tagged["version"] == "0.5.1"


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("dist", nargs="?")
    parser.add_argument("output", nargs="?")
    parser.add_argument("--tag", required=False)
    parser.add_argument("--repo", required=False)
    parser.add_argument("--notes", default="")
    parser.add_argument("--pub-date", default="")
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args()
    if args.self_test:
        self_test()
        return
    if not args.dist or not args.output:
        raise SystemExit("dist and output are required")
    if not args.tag or not args.repo:
        raise SystemExit("--tag and --repo are required")
    notes = os.environ.get("RELEASE_BODY", args.notes) or None
    pub_date = os.environ.get("RELEASE_PUBLISHED", args.pub_date) or None
    manifest = build_manifest(Path(args.dist), args.tag, args.repo, notes, pub_date)
    Path(args.output).write_text(json.dumps(manifest, indent=2) + "\n")
    print(f"wrote {args.output} with {len(manifest['platforms'])} platforms", file=sys.stderr)


if __name__ == "__main__":
    main()

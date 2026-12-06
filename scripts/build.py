#!/usr/bin/env python3
"""Unified build orchestration script for Phonoodle.

Usage:
    python scripts/build.py            # Build standalone Phonoodle executable & portable zip
    python scripts/build.py --publish  # Build and upload to GitHub Release v2
"""

from __future__ import annotations

import argparse
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def run_cmd(cmd: list[str], cwd: Path | None = None) -> None:
    print(f"\n[RUN] {' '.join(str(c) for c in cmd)}")
    result = subprocess.run(cmd, cwd=str(cwd or ROOT))
    if result.returncode != 0:
        print(f"[ERROR] Command failed with exit code {result.returncode}: {' '.join(str(c) for c in cmd)}")
        sys.exit(result.returncode)


def clean_duplicate_dlls(dist_dir: Path) -> None:
    """Ensure only the canonical _internal/phonoodle_engine.dll is kept."""
    redundant_paths = [
        dist_dir / "phonoodle_engine.dll",
        dist_dir / "assets" / "bin",
        dist_dir / "_internal" / "assets" / "bin",
    ]
    for p in redundant_paths:
        if p.is_file():
            p.unlink(missing_ok=True)
            print(f"  [CLEAN] Removed redundant file: {p.relative_to(dist_dir)}")
        elif p.is_dir():
            shutil.rmtree(p, ignore_errors=True)
            print(f"  [CLEAN] Removed redundant dir: {p.relative_to(dist_dir)}")


def create_zip(source_dir: Path, zip_dest: Path) -> int:
    """Create a zip archive using tar.exe or shutil.make_archive."""
    zip_dest.parent.mkdir(parents=True, exist_ok=True)
    if zip_dest.exists():
        zip_dest.unlink()

    print(f"\n[ARCHIVE] Compressing {source_dir.name} -> {zip_dest.name}...")
    tar_exe = shutil.which("tar")
    if tar_exe:
        run_cmd([tar_exe, "-a", "-c", "-f", str(zip_dest), "-C", str(source_dir.parent), source_dir.name])
    else:
        archive_base = str(zip_dest.with_suffix(""))
        shutil.make_archive(archive_base, "zip", root_dir=str(source_dir.parent), base_dir=source_dir.name)

    size_mb = zip_dest.stat().st_size / (1024 * 1024)
    print(f"[ARCHIVE SUCCESS] Created {zip_dest} ({size_mb:.2f} MB)")
    return zip_dest.stat().st_size


def build_app() -> Path:
    print("\n" + "=" * 60)
    print(" BUILDING PHONOODLE STANDALONE DISTRIBUTION")
    print("=" * 60)
    spec_path = ROOT / "Phonoodle.spec"
    target_dist = ROOT / "dist"
    work_temp = ROOT / "build" / "Phonoodle"

    shutil.rmtree(work_temp, ignore_errors=True)

    run_cmd([
        sys.executable, "-m", "PyInstaller",
        str(spec_path),
        "--noconfirm",
        "--distpath", str(target_dist),
        "--workpath", str(work_temp),
    ])

    app_dir = target_dist / "Phonoodle"
    clean_duplicate_dlls(app_dir)

    zip_out = target_dist / "Phonoodle-v2-windows-x64.zip"
    create_zip(app_dir, zip_out)

    print(f"[COMPLETE] Phonoodle executable ready at: {app_dir / 'Phonoodle.exe'}")
    print(f"[COMPLETE] Phonoodle archive ready at:    {zip_out}")
    return zip_out


def publish_release() -> None:
    build_app()
    print("\n[PUBLISH] Publishing distribution to GitHub Release v2...")
    pub_script = ROOT / "scripts" / "publish_release.py"
    run_cmd([sys.executable, str(pub_script)])


def main() -> None:
    parser = argparse.ArgumentParser(description="Phonoodle Build Orchestrator")
    parser.add_argument("--publish", action="store_true", help="Build and upload to GitHub Release v2")
    args = parser.parse_args()

    if args.publish:
        publish_release()
    else:
        build_app()


if __name__ == "__main__":
    main()

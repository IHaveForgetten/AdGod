#!/usr/bin/env python3
"""Bundle AdGod Home Web UI into home/web/dist/ using esbuild."""

from __future__ import annotations

import os
import shutil
import subprocess
import sys
from pathlib import Path

WEB_DIR = Path(__file__).resolve().parent
HOME_DIR = WEB_DIR.parent
REPO_ROOT = HOME_DIR.parent
DIST_DIR = WEB_DIR / "dist"


def find_esbuild() -> str:
    env_bin = os.environ.get("ESBUILD_BIN")
    if env_bin and Path(env_bin).is_file():
        return env_bin

    candidates = [
        REPO_ROOT / "node_modules" / "@esbuild" / "win32-x64" / "esbuild.exe",
        REPO_ROOT / "node_modules" / ".bin" / "esbuild.exe",
        REPO_ROOT / "node_modules" / ".bin" / "esbuild",
    ]
    for c in candidates:
        if c.is_file():
            return str(c)

    which_bin = shutil.which("esbuild")
    if which_bin:
        return which_bin

    raise FileNotFoundError(
        "Could not locate esbuild binary. Set ESBUILD_BIN or install esbuild."
    )


def main() -> int:
    esbuild = find_esbuild()
    print(f"[build.py] Using esbuild: {esbuild}")

    if DIST_DIR.exists():
        shutil.rmtree(DIST_DIR)
    DIST_DIR.mkdir(parents=True, exist_ok=True)

    entry_ts = WEB_DIR / "src" / "main.ts"
    entry_css = WEB_DIR / "src" / "styles" / "main.css"

    if not entry_ts.is_file():
        print(f"[build.py] Missing entry: {entry_ts}", file=sys.stderr)
        return 1

    # Bundle TypeScript
    cmd_js = [
        esbuild,
        str(entry_ts),
        "--bundle",
        "--minify",
        "--format=iife",
        "--target=es2020",
        "--charset=utf8",
        f"--outfile={DIST_DIR / 'app.js'}",
    ]
    res_js = subprocess.run(cmd_js, check=False)
    if res_js.returncode != 0:
        return res_js.returncode

    # Bundle CSS
    if entry_css.is_file():
        cmd_css = [
            esbuild,
            str(entry_css),
            "--bundle",
            "--minify",
            "--charset=utf8",
            f"--outfile={DIST_DIR / 'app.css'}",
        ]
        res_css = subprocess.run(cmd_css, check=False)
        if res_css.returncode != 0:
            return res_css.returncode

    # Copy static files
    for name in ("index.html", "favicon.svg"):
        src = WEB_DIR / name
        if src.is_file():
            shutil.copy2(src, DIST_DIR / name)

    total = 0
    for f in sorted(DIST_DIR.rglob("*")):
        if f.is_file():
            sz = f.stat().st_size
            total += sz
            print(f"[build.py]   {f.relative_to(DIST_DIR)}: {sz:,} bytes")
    print(f"[build.py] Done. Total bundle size: {total:,} bytes")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

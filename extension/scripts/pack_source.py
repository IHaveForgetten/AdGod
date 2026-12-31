import json
import os
import zipfile

EXT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
ROOT_DIR = os.path.abspath(os.path.join(EXT_DIR, ".."))
OUT_ZIP = os.path.join(EXT_DIR, "adgod-firefox-source.zip")

EXCLUDED_NAMES = {".DS_Store", "Thumbs.db"}

REQUIRED_FILES = [
    "package.json",
    "package-lock.json",
    "src-tauri/assets/starter_filters.txt",
    "src-tauri/assets/starter_threats.txt",
    "extension/manifest.firefox.json",
    "extension/manifest.json",
    "extension/tsconfig.json",
    "extension/vite.extension.config.ts",
    "extension/AMO_LISTING.md",
    "extension/README.md",
    "extension/scripts/build.mjs",
    "extension/scripts/generate_icons.py",
    "extension/scripts/generate_rulesets.mjs",
    "extension/scripts/pack_xpi.py",
    "extension/scripts/verify_extension.mjs",
]


def build_instructions(manifest: dict) -> str:
    gecko = manifest.get("browser_specific_settings", {}).get("gecko", {})
    name = manifest.get("name", "AdGod AdBlocker")
    version = manifest.get("version", "")
    addon_id = gecko.get("id", "")
    strict_min = gecko.get("strict_min_version", "")

    return f"""# Build Instructions — {name} (Firefox MV3)

- **Name:** {name}
- **Version:** `{version}`
- **Add-on ID:** `{addon_id}`
- **Minimum Firefox Version:** `{strict_min}`

## Prerequisites
- **Node.js** 20 LTS (or >= 18) and **npm**
- **Python** 3.x (used only to package the final `.xpi` ZIP archive and optionally regenerate icons)

## Build Steps
From the root of this extracted source archive, run:

```bash
npm ci
npm run ext:build:firefox
```

This command runs:
1. `node extension/scripts/generate_rulesets.mjs` — compiles plain-text lists in `src-tauri/assets/` into the 5 Manifest V3 `declarativeNetRequest` JSON rulesets under `extension/assets/rules/`.
2. `npx tsc -p extension/tsconfig.json --noEmit` — type-checks the extension TypeScript source.
3. `npx vite build --config extension/vite.extension.config.ts` — bundles the React UI pages (`popup`, `options`, `log`, `blocked`) into `extension/dist-firefox/`.
4. `esbuild` — bundles `background/service-worker.js`, `content/cosmetic.js`, `content/element-picker.js`, and `shared/theme-init.js`.
5. Copies `extension/manifest.firefox.json` (as `manifest.json`), icons, and generated rulesets into `extension/dist-firefox/`.
6. `python extension/scripts/pack_xpi.py` — packages `extension/dist-firefox/` into `extension/adgod-firefox.xpi`.

> **Linux / macOS note:** `extension/scripts/build.mjs` invokes `python extension/scripts/pack_xpi.py` as its final step. If `python` is not aliased to `python3` on your system, `extension/dist-firefox/` is already completely built before that step—run `python3 extension/scripts/pack_xpi.py` to produce `extension/adgod-firefox.xpi`.

## Optional Verification
```bash
npm run ext:test:firefox
```

## Outputs
- Unpacked extension: `extension/dist-firefox/`
- Packaged XPI archive: `extension/adgod-firefox.xpi`

## Source Layout
- `extension/src/` — unminified TypeScript/React 19 source:
  - `popup/`, `options/`, `log/`, `blocked/` — extension UI pages.
  - `background/` — MV3 event page (`service-worker.ts`), DNR rule manager, desktop bridge client, and optional `userScripts` manager.
  - `content/` — cosmetic filtering (`cosmetic.ts`) and interactive element picker (`element-picker.ts`).
  - `shared/` — adblock parser, company lookup table, i18n strings, storage helpers, theme helper, styles, and TypeScript types.
- `extension/assets/icons/` — pre-generated PNG extension icons (generator script included at `extension/scripts/generate_icons.py`).
- `src-tauri/assets/starter_filters.txt` & `src-tauri/assets/starter_threats.txt` — plain-text filter and threat lists compiled into the 5 static `declarativeNetRequest` JSON rulesets by `extension/scripts/generate_rulesets.mjs`.
- `extension/scripts/` — build, ruleset generation, icon generation, XPI packaging, and verification scripts.

## Notes for Reviewers
- **Third-party runtime (`innerHTML` warning):** The only dynamic `innerHTML` assignments in the built UI chunks come from unmodified upstream `react-dom` (React 19 installed from npm via `package-lock.json`). The extension source under `extension/src/` does not use `dangerouslySetInnerHTML`.
- **No external runtime dependencies or remote code execution:** All bundled code is produced locally from `extension/src/` and the npm packages locked in `package-lock.json`.
"""


def add_bytes(zf: zipfile.ZipFile, arcname: str, data: bytes) -> None:
    info = zipfile.ZipInfo(arcname, date_time=(2026, 1, 1, 0, 0, 0))
    info.compress_type = zipfile.ZIP_DEFLATED
    info.external_attr = 0o644 << 16
    zf.writestr(info, data)


def collect_dir_files(rel_dir: str, only_ext: str | None = None) -> list[str]:
    abs_dir = os.path.join(ROOT_DIR, rel_dir)
    if not os.path.isdir(abs_dir):
        raise SystemExit(f"Missing required directory: {abs_dir}")
    collected = []
    for root, dirs, files in os.walk(abs_dir):
        dirs.sort()
        files.sort()
        for name in files:
            if name in EXCLUDED_NAMES:
                continue
            if only_ext and not name.lower().endswith(only_ext):
                continue
            abs_path = os.path.join(root, name)
            rel_path = os.path.relpath(abs_path, ROOT_DIR).replace(os.sep, "/")
            collected.append(rel_path)
    return collected


def main() -> None:
    manifest_path = os.path.join(ROOT_DIR, "extension", "manifest.firefox.json")
    if not os.path.isfile(manifest_path):
        raise SystemExit(f"Missing required file: {manifest_path}")
    with open(manifest_path, "r", encoding="utf-8") as f:
        manifest = json.load(f)

    files_to_pack: list[str] = []
    for rel_path in REQUIRED_FILES:
        abs_path = os.path.join(ROOT_DIR, rel_path)
        if not os.path.isfile(abs_path):
            raise SystemExit(f"Missing required file: {abs_path}")
        files_to_pack.append(rel_path.replace(os.sep, "/"))

    files_to_pack.extend(collect_dir_files("extension/src"))
    files_to_pack.extend(collect_dir_files("extension/assets/icons", only_ext=".png"))

    # Deduplicate and sort deterministically
    unique_files = sorted(set(files_to_pack))

    instructions_bytes = build_instructions(manifest).encode("utf-8")

    file_count = 0
    with zipfile.ZipFile(OUT_ZIP, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=9) as zf:
        add_bytes(zf, "BUILD_INSTRUCTIONS.md", instructions_bytes)
        file_count += 1
        for rel_path in unique_files:
            abs_path = os.path.join(ROOT_DIR, rel_path)
            with open(abs_path, "rb") as f:
                add_bytes(zf, rel_path, f.read())
            file_count += 1

    print(f"Packed {file_count} files into {OUT_ZIP} ({os.path.getsize(OUT_ZIP):,} bytes)")


if __name__ == "__main__":
    main()

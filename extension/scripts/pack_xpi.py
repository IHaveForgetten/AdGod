import os
import zipfile

EXT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
DIST_DIR = os.path.join(EXT_DIR, "dist-firefox")
OUT_XPI = os.path.join(EXT_DIR, "adgod-firefox.xpi")

EXCLUDED_NAMES = {"CHROMEWEBSTORE.md", "AMO_LISTING.md", "README.md", ".DS_Store"}

if not os.path.isfile(os.path.join(DIST_DIR, "manifest.json")):
    raise SystemExit(f"Missing manifest.json in {DIST_DIR}")

file_count = 0
with zipfile.ZipFile(OUT_XPI, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=9) as zf:
    for root, dirs, files in os.walk(DIST_DIR):
        dirs.sort()
        files.sort()
        for name in files:
            if name in EXCLUDED_NAMES:
                continue
            abs_path = os.path.join(root, name)
            rel_path = os.path.relpath(abs_path, DIST_DIR).replace(os.sep, "/")
            info = zipfile.ZipInfo(rel_path, date_time=(2026, 1, 1, 0, 0, 0))
            info.compress_type = zipfile.ZIP_DEFLATED
            info.external_attr = 0o644 << 16
            with open(abs_path, "rb") as f:
                zf.writestr(info, f.read())
            file_count += 1

print(f"Packed {file_count} files into {OUT_XPI} ({os.path.getsize(OUT_XPI):,} bytes)")

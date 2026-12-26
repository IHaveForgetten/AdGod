import { execSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { build as esbuild } from "esbuild";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const extDir = path.resolve(__dirname, "..");
const rootDir = path.resolve(extDir, "..");
const iconsDir = path.join(extDir, "assets", "icons");
const rulesDir = path.join(extDir, "assets", "rules");

const targetArg =
  process.argv.find((a) => a.startsWith("--target="))?.split("=")[1] ?? "chrome";
if (!["chrome", "firefox", "all"].includes(targetArg)) {
  console.error(`Invalid --target=${targetArg}. Expected chrome | firefox | all.`);
  process.exit(1);
}

const targets = targetArg === "all" ? ["chrome", "firefox"] : [targetArg];

function run(cmd, env = process.env) {
  console.log(`> ${cmd}`);
  execSync(cmd, { cwd: rootDir, stdio: "inherit", env });
}

// Manual recursive copy: Node's fs.cpSync crashes (0xC0000409) on Windows when the project path contains non-ASCII characters
function copyDir(src, dest) {
  fs.mkdirSync(dest, { recursive: true });
  for (const entry of fs.readdirSync(src, { withFileTypes: true })) {
    const from = path.join(src, entry.name);
    const to = path.join(dest, entry.name);
    if (entry.isDirectory()) copyDir(from, to);
    else fs.copyFileSync(from, to);
  }
}

// 1. Ensure icons & rulesets exist
if (!fs.existsSync(path.join(iconsDir, "icon-128.png"))) {
  run(`python "${path.join(__dirname, "generate_icons.py")}"`);
}
run(`node "${path.join(__dirname, "generate_rulesets.mjs")}"`);

// 2. Type-check extension TypeScript once
run(`npx tsc -p "${path.join(extDir, "tsconfig.json")}" --noEmit`);

// 3. Build each requested browser target
for (const browser of targets) {
  const outName = browser === "firefox" ? "dist-firefox" : "dist";
  const distDir = path.join(extDir, outName);
  const manifestSrc =
    browser === "firefox"
      ? path.join(extDir, "manifest.firefox.json")
      : path.join(extDir, "manifest.json");
  const esTarget = browser === "firefox" ? "firefox128" : "chrome120";

  console.log(`\n--- Building AdGod MV3 for ${browser} -> ${distDir} ---`);

  // Build React HTML pages via Vite into target dist dir
  run(`npx vite build --config "${path.join(extDir, "vite.extension.config.ts")}"`, {
    ...process.env,
    EXT_OUT_DIR: outName,
  });

  // Bundle background script, content scripts, and theme-init via esbuild
  await esbuild({
    entryPoints: [path.join(extDir, "src/background/service-worker.ts")],
    outfile: path.join(distDir, "background/service-worker.js"),
    bundle: true,
    format: "esm",
    target: esTarget,
    platform: "browser",
    minify: true,
  });

  await esbuild({
    entryPoints: [path.join(extDir, "src/content/cosmetic.ts")],
    outfile: path.join(distDir, "content/cosmetic.js"),
    bundle: true,
    format: "iife",
    target: esTarget,
    platform: "browser",
    minify: true,
  });

  await esbuild({
    entryPoints: [path.join(extDir, "src/content/element-picker.ts")],
    outfile: path.join(distDir, "content/element-picker.js"),
    bundle: true,
    format: "iife",
    target: esTarget,
    platform: "browser",
    minify: true,
  });

  await esbuild({
    entryPoints: [path.join(extDir, "src/shared/theme-init.ts")],
    outfile: path.join(distDir, "shared/theme-init.js"),
    bundle: true,
    format: "iife",
    target: esTarget,
    platform: "browser",
    minify: true,
  });

  // Copy browser-specific manifest.json, icons, and rulesets
  fs.copyFileSync(manifestSrc, path.join(distDir, "manifest.json"));
  copyDir(iconsDir, path.join(distDir, "icons"));
  copyDir(rulesDir, path.join(distDir, "rules"));

  if (browser === "firefox") {
    run(`python "${path.join(__dirname, "pack_xpi.py")}"`);
  }

  console.log(`✅ Built AdGod (${browser}) to ${distDir}`);
}

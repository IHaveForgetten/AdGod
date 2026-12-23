# AdGod Browser Extension (Chrome / Edge / Firefox MV3)

AdGuard-inspired Manifest V3 companion extension for **AdGod**, supporting both Chromium (Chrome / Edge) and Mozilla Firefox.

## Build & Verify
```powershell
cd e:\WorkSpace\AdGod
npm run ext:build          # Chrome/Edge -> extension/dist
npm run ext:build:firefox  # Firefox -> extension/dist-firefox + extension/adgod-firefox.xpi
npm run ext:build:all      # Build both targets
npm run ext:test           # Verify Chrome/Edge build
npm run ext:test:firefox   # Verify Firefox build + XPI archive
```

## Load Unpacked in Chrome / Edge
1. Open `chrome://extensions` (Chrome) or `edge://extensions` (Edge).
2. Enable **Developer mode** (开发者模式).
3. Click **Load unpacked** (加载已解压的扩展程序) and select `e:\WorkSpace\AdGod\extension\dist`.
4. *(Optional for Userscripts)* On Chrome 138+, open the extension's **Details** page and turn on **Allow User Scripts**.

## Load in Firefox
1. **Temporary Add-on (standard Firefox)**:
   - Open `about:debugging#/runtime/this-firefox`.
   - Click **Load Temporary Add-on…** (临时载入附加组件…).
   - Select `e:\WorkSpace\AdGod\extension\dist-firefox\manifest.json`.
   - Click the AdGod icon and grant site access (`http://*/*`, `https://*/*`) if prompted by Firefox MV3.
2. **Packaged `.xpi` (Firefox Developer Edition / Nightly with `xpinstall.signatures.required = false`)**:
   - Drag and drop `e:\WorkSpace\AdGod\extension\adgod-firefox.xpi` into Firefox, or install via `about:addons`.
3. **Optional — Exact DNR rule IDs in Filtering Log**:
   - Open `about:config` and set `extensions.dnr.feedback` to `true`.
   - *(Note: Even without this flag, AdGod automatically records blocked requests via observe-only `webRequest.onErrorOccurred`.)*
4. **Optional — Userscripts**:
   - Open AdGod **Options → 扩展脚本 / Userscripts** and click **授予用户脚本权限 / Grant Permission**.

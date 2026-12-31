# Firefox Add-ons (AMO) Listing — AdGod AdBlocker

- **Add-on ID:** `adgod-adblocker-fb27136a@adgod.app`
- **Minimum Firefox Version:** `142.0` (supports built-in `data_collection_permissions` on Desktop & Android)
- **Version:** `1.0.1`
- **Data Collection Declaration:** `required: ["none"]` (no browsing data or telemetry is collected or transmitted outside the browser)

## Key Firefox MV3 Adaptations
- Uses non-persistent event page (`background.scripts` with `type: "module"`) instead of `service_worker`.
- Uses `options_ui` with `open_in_tab: true`.
- Declares `userScripts` under `optional_permissions` (requested at runtime via 1-click button in Options → Userscripts).
- Provides a 1-click host-permissions grant banner (`http://*/*`, `https://*/*`) in Popup and Options so Firefox MV3 users can enable full-site filtering immediately.
- Falls back cleanly from `declarativeNetRequest.setExtensionActionOptions` (unsupported on Firefox) to manual per-tab badge updates, and supplements `onRuleMatchedDebug` with `webRequest.onErrorOccurred` (`NS_ERROR_ABORT`) telemetry.

## Permissions Justification
| Permission | Type | Justification |
| --- | --- | --- |
| `declarativeNetRequest` | Required | Blocks ads, trackers, and malicious domains using browser-native rules. |
| `declarativeNetRequestWithHostAccess` | Required | Applies privacy header rules (DNT/Sec-GPC) and custom subscriptions on granted sites. |
| `declarativeNetRequestFeedback` | Required | Records exact matched rule IDs in Filtering Log when `extensions.dnr.feedback = true`. |
| `webRequest` | Required | Observe-only fallback for per-tab blocked counters and Filtering Log in Firefox. |
| `storage` | Required | Stores settings, allowlist, custom rules, statistics, and userscripts locally. |
| `tabs` | Required | Displays active tab hostname, per-site protection state, and badge counts. |
| `scripting` | Required | Injects the interactive visual element picker on explicit user click. |
| `contextMenus` | Required | Right-click shortcuts to pick elements, block links/images, pause site, or open log. |
| `alarms` | Required | Periodic refresh of custom subscriptions and cleanup of expired threat bypasses. |
| `userScripts` | Optional | Runs user-supplied `.user.js` scripts only after explicit user grant. |

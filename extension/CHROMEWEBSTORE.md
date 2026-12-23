# Chrome Web Store Listing — AdGod AdBlocker

- **Last Updated:** 2026-12-20
- **Version:** 1.0.0
- **Category:** Productivity / Privacy

## Summary (max 132 chars)
Blocks ads, trackers, and malicious domains, removes URL tracking parameters, picks page elements to hide, and manages userscripts.

## Detailed Description
AdGod AdBlocker helps you browse faster and more privately with:
- **Ad & Tracker Blocking**: Blocks known advertising, analytics, and social tracking requests across websites.
- **Visual Element Picker**: Click any distracting banner or pop-up directly on a page to hide it with a custom rule.
- **Privacy Protection**: Removes tracking parameters from links (such as UTM, fbclid, gclid, and spm) and sends Do Not Track / Global Privacy Control signals.
- **Browsing Security**: Warns you before visiting known phishing, malware, or cryptomining domains, with optional 15-minute temporary bypass.
- **Filtering Log & Statistics**: Inspect blocked requests, view which companies attempt to track your browsing, and block or allow domains in one click.
- **Userscript Manager**: Import, edit, and run custom `.user.js` scripts on matching sites when user scripts are enabled in your browser.
- **Light, Dark & System Themes**: Clean bilingual UI (Chinese & English).

## Permissions Justification
| Permission | Justification |
| --- | --- |
| `declarativeNetRequest` | Blocks ads, trackers, and malicious domains and strips URL tracking parameters using browser-native filtering rules without reading page contents. |
| `declarativeNetRequestWithHostAccess` | Applies user-defined request header privacy controls (such as DNT/Sec-GPC) and custom filter subscription rules across websites. |
| `declarativeNetRequestFeedback` | Records matched filtering rules in the real-time Filtering Log and Statistics dashboard while running in unpacked/developer mode. |
| `storage` | Persists user settings, allowlist, custom rules, statistics, and userscripts locally on the user's device. |
| `tabs` | Reads the active tab's hostname to show per-site protection status, badge counts, and allowlist toggling. |
| `scripting` | Injects the interactive visual element picker overlay only when the user explicitly clicks "Block element" in the popup or context menu. |
| `contextMenus` | Provides quick right-click actions to launch the element picker, block a clicked image/link, pause protection on the site, or open the filtering log. |
| `alarms` | Schedules periodic refresh of user-added online filter subscriptions and cleanup of expired temporary threat bypasses. |
| `userScripts` | Runs user-supplied `.user.js` enhancement scripts when explicitly enabled by the user in browser extension settings. |
| `host_permissions` (`http://*/*`, `https://*/*`) | Required to block ads/trackers, apply element-hiding stylesheets, and run matching user scripts on websites visited by the user. |

## Privacy & Data Use
- All filtering, statistics, and rules are stored locally inside the browser (`chrome.storage`).
- AdGod does not collect, sell, or transmit browsing history or personal data to any external server.
- External network requests occur only when the user explicitly enables or refreshes online filter subscription URLs.

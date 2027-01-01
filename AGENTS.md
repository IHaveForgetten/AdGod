# AdGod 多端协作规则（AGENTS.md）

> 本文件位于仓库根目录，供 Antigravity 总控主对话与各端专属子代理自动加载。完整契约与历史规约见 [docs/sync/PROTOCOL.md](./docs/sync/PROTOCOL.md) 与 [docs/sync/ROADMAP.md](./docs/sync/ROADMAP.md)。

## 1. 六角色与单写者目录矩阵

| 角色 | 子代理类型 | 独占可写路径 | 只读参考（严禁修改） |
| :--- | :--- | :--- | :--- |
| **总控主对话** | （当前主对话） | `AGENTS.md`、`docs/sync/PROTOCOL.md`、`docs/sync/ROADMAP.md`、`docs/sync/tasks/**` | 全仓库业务代码、`docs/sync/reports/*.md`、`STATUS.md`、`MESSAGES.md` |
| **Desktop (Windows & macOS) & Extension** | `adgod-desktop-worker` | `src/**`、`src-tauri/**`、`extension/**`、`package.json`、`README.md`、`docs/sync/reports/desktop.md` | `AGENTS.md`、`docs/sync/{PROTOCOL,ROADMAP}.md`、`docs/sync/tasks/desktop.md` |
| **Android** | `adgod-android-worker` | `android/**`、`docs/sync/reports/android.md` | `AGENTS.md`、`src-tauri/assets/*`、`src-tauri/src/engine/company_db.rs`、`src/i18n/*`、`src-tauri/src/telemetry/sqlite.rs`、`docs/sync/{PROTOCOL,ROADMAP}.md`、`docs/sync/tasks/android.md` |
| **iOS** | `adgod-ios-worker` | `ios/**`、`docs/sync/reports/ios.md` | `AGENTS.md`、`src-tauri/assets/*`、`src-tauri/icons/*`、`src-tauri/src/engine/company_db.rs`、`src/i18n/*`、`docs/sync/{PROTOCOL,ROADMAP}.md`、`docs/sync/tasks/ios.md` |
| **Home** | `adgod-home-worker` | `home/**`、`docs/sync/reports/home.md` | `AGENTS.md`、`src-tauri/assets/*`、`src-tauri/src/engine/company_db.rs`、`src-tauri/src/dns/*`、`src-tauri/src/telemetry/sqlite.rs`、`src/styles/*`、`src/i18n/*`、`docs/sync/PROTOCOL.md`、`docs/sync/ROADMAP.md`、`docs/sync/tasks/home.md` |
| **Repo Ops（长期杂务）** | `adgod-ops-worker` | 仓库根工程配置（`.gitignore`、`.github/workflows/**`）及经总控授权的安全 Git 索引维护（仅 `--cached`）与发布/CI 杂务 | 全仓业务代码、`docs/sync/{PROTOCOL,ROADMAP}.md`、`docs/sync/tasks/**`、`docs/sync/reports/**` |

## 2. 协作协议（内部子代理直连 + `docs/sync/` 持久文档）

- **总控直连调度（默认模式）**：所有需求统一发给总控主对话，由主对话通过内置 `invoke_subagent` / `send_message` 直接派发、并行唤醒并验收各端专属子代理（无需用户手动复制指令或切换窗口）。
- **持久文档（`docs/sync/`）**：
  - 统一契约与 API：`docs/sync/PROTOCOL.md`
  - 全局看板与依赖：`docs/sync/ROADMAP.md`
  - 任务单：`docs/sync/tasks/{desktop,android,ios,home}.md`（主对话顶部追加）
  - 正式交付回执：`docs/sync/reports/{desktop,android,ios,home}.md`（各端顶部倒序写入）
- *（注：原 `MCP Agent Mail` 已于 2026-12-27 停用，不再要求启动本地 `127.0.0.1:8765` 服务或调用其邮箱/租约工具。）*

## 3. 标准作业流程

### 子代理（`adgod-desktop-worker` / `adgod-android-worker` / `adgod-ios-worker` / `adgod-home-worker`）
1. **读任务**：读取 `docs/sync/PROTOCOL.md` 相关章节与 `docs/sync/tasks/<端>.md` 顶部任务。
2. **开发、测试与构建**：严格在独占目录内完成改动与验证；若阻塞或需改跨端契约，立即在回执 `reports/<端>.md` 标 `BLOCKED` / `NEED_DECISION` 并直接回报总控主对话。
3. **写回执与回报**：在 `docs/sync/reports/<端>.md` 顶部按同一 `[T-YYYYMMDD-NN]` 写入状态、改动清单、测试与产物路径/字节大小、跨端问题，并直接向主对话返回简洁完成摘要。

### 总控主对话
- 跨端契约变更先更新 `docs/sync/PROTOCOL.md`，再更新 `ROADMAP.md` 与 `tasks/*.md`，随后直接通过 `invoke_subagent` / `send_message` 拉起或唤醒对应子代理（无依赖任务并行执行）。
- 验收时读取 `reports/*.md`，抽查关键代码/产物与版本冻结情况，通过后在 `tasks/<端>.md` 与 `ROADMAP.md` 标为 `VERIFIED`。

## 4. 全局红线
- **品牌与视觉**：严格使用 **`AdGod`**（`A`、`G` 大写：`AdGod`、`AdGod AdBlocker`、`AdGod for macOS`、`AdGod for Android`、`AdGod for iOS`、`AdGod Home`），主色 `#67B279`。
- **版本号冻结**：全端当前为 `1.0.2`（Android `versionCode = 10002`，iOS `CURRENT_PROJECT_VERSION = 10002`）；未经用户明确要求，严禁修改版本号。
- **环境红线**：Windows PowerShell 5.1（严禁 `&&` / `||`）；严禁修改系统代理（`127.0.0.1:7890` / FlClash）；严禁触碰 `e:\WorkSpace\RustGuard`；并发期间严禁执行 `git checkout` / `git reset` / `git clean`；不要强制向仓库 `.git/hooks` 安装 pre-commit 钩子。
- **构建约束**：前端/扩展打包复用 `e:\WorkSpace\AdGod\node_modules\@esbuild\win32-x64\esbuild.exe` + Python；桌面端 Rust 测试使用 `cargo test --lib --release`；Android 保留 `android/gradle.properties` 中规避 ZHAOXIN CPU C2 JIT 崩溃的配置；Home 端使用 `--release -j 1` 并在冒烟测试时绕过系统代理；macOS 与 iOS 端在 Windows 本地完成源码/配置/静态校验，由 GitHub Actions `macos-latest` 云端 Xcode/Rust 实机编译与打包。

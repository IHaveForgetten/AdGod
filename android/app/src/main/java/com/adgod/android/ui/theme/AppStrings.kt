package com.adgod.android.ui.theme

import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf

@Immutable
data class AppStrings(
    val isZh: Boolean,
    val navHome: String = if (isZh) "主页" else "Home",
    val navProtection: String = if (isZh) "防护" else "Protection",
    val navStats: String = if (isZh) "统计" else "Statistics",
    val navSettings: String = if (isZh) "设置" else "Settings",

    val protectedTitle: String = if (isZh) "保护已开启" else "Protected",
    val pausedTitle: String = if (isZh) "保护已暂停" else "Paused",
    val startingTitle: String = if (isZh) "正在启动…" else "Starting…",
    val statusHintOn: String = if (isZh) "本地 VPN 与 DNS 过滤正在守护设备" else "Local VPN and DNS filtering are active",
    val statusHintOff: String = if (isZh) "点击盾牌开关开启全局防护" else "Tap the shield to turn protection on",
    val statusProxyMode: String = if (isZh) "仅本地代理共存模式运行中" else "Local proxy coexistence mode active",

    val adsBlocked: String = if (isZh) "广告拦截" else "Ads blocked",
    val trackersBlocked: String = if (isZh) "追踪器" else "Trackers",
    val dnsBlocked: String = if (isZh) "DNS 拦截" else "DNS blocked",
    val threatsBlocked: String = if (isZh) "威胁拦截" else "Threats",
    val dataSaved: String = if (isZh) "节省流量" else "Data saved",
    val totalRequests: String = if (isZh) "总请求数" else "Total requests",
    val blockRate: String = if (isZh) "拦截率" else "Block rate",
    val companies: String = if (isZh) "公司" else "Companies",
    val apps: String = if (isZh) "应用" else "Apps",
    val domains: String = if (isZh) "域名" else "Domains",

    val adBlocker: String = if (isZh) "广告拦截" else "Ad Blocker",
    val dnsProtection: String = if (isZh) "DNS 保护" else "DNS Protection",
    val stealthMode: String = if (isZh) "跟踪保护" else "Tracking Protection",
    val browsingSecurity: String = if (isZh) "浏览安全" else "Browsing Security",
    val appManagement: String = if (isZh) "应用管理" else "App Management",
    val httpsFiltering: String = if (isZh) "HTTPS 过滤" else "HTTPS Filtering",
    val filteringLog: String = if (isZh) "实时过滤日志" else "Filtering Log",

    val block: String = if (isZh) "屏蔽" else "Block",
    val allow: String = if (isZh) "放行" else "Allow",
    val clear: String = if (isZh) "清空" else "Clear",
    val save: String = if (isZh) "保存" else "Save",
    val cancel: String = if (isZh) "取消" else "Cancel",
    val add: String = if (isZh) "添加" else "Add",
    val updateAll: String = if (isZh) "全部更新" else "Update all",
    val noData: String = if (isZh) "暂无数据" else "No data yet",
    val search: String = if (isZh) "搜索…" else "Search…",
    val back: String = if (isZh) "返回" else "Back",

    val adGodHomeTitle: String = if (isZh) "局域网 AdGod Home" else "LAN AdGod Home",
    val adGodHomeDesc: String = if (isZh) "一键将上游 DNS 指向 NAS / 路由器上的 AdGod Home" else "Point upstream DNS to AdGod Home on your LAN",
    val adGodHomeImportTitle: String = if (isZh) "确认导入 AdGod Home" else "Confirm AdGod Home Import",
    val adGodHomeImportWarning: String = if (isZh) "请核对以下局域网服务器与协议信息，确认后才会写入并启用" else "Review the server details below before enabling",
    val adGodHomePasteLink: String = if (isZh) "粘贴导入链接" else "Paste Link",
    val adGodHomeImportFile: String = if (isZh) "导入配置文件" else "Import File",
    val adGodHomeConfirmApply: String = if (isZh) "确认一键导入并启用" else "Confirm & Enable",
    val adGodHomeAllowInsecureTls: String = if (isZh) "允许局域网自签 TLS 证书" else "Allow LAN self-signed TLS",
    val adGodHomeSyncRulesLabel: String = if (isZh) "同时同步 Home 过滤规则（Schema v1）" else "Also sync Home filter rules (Schema v1)",
    val adGodHomeClientIdLabel: String = if (isZh) "客户端标识 (ClientID)" else "ClientID",
    val adGodHomeTokenIncluded: String = if (isZh) "已携带 API Token（脱敏）" else "API Token included (masked)",
    val adGodHomeProbeBtn: String = if (isZh) "探测状态" else "Probe",
    val adGodHomeInvalidClientId: String = if (isZh) "仅允许字母、数字、.、_、-（最多 64 位）" else "Only [A-Za-z0-9._-] up to 64 chars allowed",
    val proxyConflictTitle: String = if (isZh) "代理防冲突与网络" else "Proxy Anti-Conflict & Network",
    val backupSyncTitle: String = if (isZh) "跨端配置互导 (Schema v1)" else "Config Sync (Schema v1)",
    val exportConfig: String = if (isZh) "导出配置 JSON" else "Export Config JSON",
    val importConfig: String = if (isZh) "导入配置 JSON" else "Import Config JSON",

    val webDavTitle: String = if (isZh) "WebDAV 云端备份与恢复" else "WebDAV Cloud Backup & Restore",
    val webDavSubtitle: String = if (isZh) "与桌面端 AdGod / AdGod Home 共享加密备份目录" else "Sync encrypted backups with AdGod Desktop & AdGod Home",
    val webDavEnable: String = if (isZh) "启用 WebDAV 备份" else "Enable WebDAV backup",
    val webDavServerUrl: String = if (isZh) "WebDAV 服务器地址" else "Server URL",
    val webDavUsername: String = if (isZh) "用户名" else "Username",
    val webDavPassword: String = if (isZh) "密码 / 应用专用密码" else "Password / App password",
    val webDavRemoteDir: String = if (isZh) "远程目录" else "Remote directory",
    val webDavAllowInsecureTls: String = if (isZh) "允许局域网自签 TLS 证书" else "Allow LAN self-signed TLS",
    val webDavEncryptionPassword: String = if (isZh) "端到端加密密码（可选）" else "Encryption password (optional)",
    val webDavEncryptionHint: String = if (isZh) "留空则明文 JSON；填写则使用 PBKDF2-HMAC-SHA256 + AES-256-GCM 加密" else "Empty = plaintext JSON; non-empty = PBKDF2-HMAC-SHA256 + AES-256-GCM",
    val webDavAutoBackup: String = if (isZh) "自动定时备份" else "Automatic scheduled backup",
    val webDavIntervalHours: String = if (isZh) "备份间隔（小时）" else "Interval (hours)",
    val webDavMaxBackups: String = if (isZh) "保留本端份数（0=不限）" else "Keep Android backups (0 = all)",
    val webDavTestConnection: String = if (isZh) "测试连接" else "Test",
    val webDavBackupNow: String = if (isZh) "立即备份" else "Backup Now",
    val webDavRefreshList: String = if (isZh) "刷新列表" else "Refresh",
    val webDavRestore: String = if (isZh) "恢复" else "Restore",
    val webDavDelete: String = if (isZh) "删除" else "Delete",
    val webDavEncryptedBadge: String = if (isZh) "加密" else "Encrypted",
    val webDavPlainBadge: String = if (isZh) "明文" else "Plain",
    val webDavEmptyList: String = if (isZh) "云端暂无匹配备份，点击“刷新列表”或“立即备份”" else "No backups yet. Tap Refresh or Backup Now.",
    val webDavLastBackup: String = if (isZh) "上次备份" else "Last backup",
    val webDavRestoreTitle: String = if (isZh) "确认从云端恢复备份" else "Confirm Backup Restore",
    val webDavRestoreWarning: String = if (isZh) "将恢复规则订阅、用户规则、白名单、DNS 与隐私设置；自动保留本机 WebDAV、AdGod Home、出站代理、应用策略与 HTTPS 设置。" else "Restores filter lists, rules, allowlist, DNS & privacy settings. Local WebDAV, AdGod Home, proxy, app policies & HTTPS settings stay untouched.",
    val webDavDeleteTitle: String = if (isZh) "确认删除云端备份" else "Confirm Backup Deletion",
    val webDavDeleteWarning: String = if (isZh) "删除后无法撤销，确定移除以下远程文件吗？" else "This cannot be undone. Delete the remote backup below?",
    val webDavDecryptPasswordLabel: String = if (isZh) "解密密码" else "Decryption password",
    val webDavDecryptPasswordRequired: String = if (isZh) "此备份已加密，请输入解密密码" else "This backup is encrypted. Enter password to decrypt.",

    val sysCaTitle: String = if (isZh) "系统证书（Root / Magisk / KernelSU）" else "System Certificate (Root / Magisk / KernelSU)",
    val sysCaDesc: String = if (isZh) "通过 Magisk / KernelSU (SukiSU) / APatch 官方模块 CLI 将 AdGod Personal Root CA 移入系统受信任证书区（兼容 Android 7–15 / APEX Conscrypt）" else "Install AdGod Personal Root CA into the system trust store via Magisk / KernelSU (SukiSU) / APatch CLI (Android 7–15 / APEX Conscrypt)",
    val sysCaStateActive: String = if (isZh) "已生效（系统信任）" else "Active (system trusted)",
    val sysCaStatePendingReboot: String = if (isZh) "模块已安装（重启后生效）" else "Installed (reboot required)",
    val sysCaStateCertChanged: String = if (isZh) "证书已更新（需重新安装模块）" else "CA updated (reinstall module)",
    val sysCaStateNotInstalled: String = if (isZh) "未安装" else "Not installed",
    val sysCaStateDisabled: String = if (isZh) "模块已禁用" else "Module disabled",
    val sysCaStatePendingRemove: String = if (isZh) "待重启移除" else "Pending removal",
    val sysCaStatePendingUpdate: String = if (isZh) "待重启更新" else "Pending update",
    val sysCaUserOnlyHint: String = if (isZh) "检测到仅安装在用户证书区（user:），非系统信任区（system:），全应用 HTTPS 过滤需通过下方模块安装。" else "Detected only in User CA store (user:), not System CA store (system:). Install the module below for full-app HTTPS filtering.",
    val sysCaInstallBtn: String = if (isZh) "一键安装 / 更新模块" else "Install / Update Module",
    val sysCaUninstallBtn: String = if (isZh) "卸载模块" else "Uninstall Module",
    val sysCaExportZipBtn: String = if (isZh) "导出 Magisk 模块 ZIP" else "Export Module ZIP",
    val sysCaCheckBtn: String = if (isZh) "检测 Root 与模块状态" else "Check Root & Module",
    val sysCaRefreshBtn: String = if (isZh) "刷新状态" else "Refresh",
    val sysCaActiveHint: String = if (isZh) "系统证书已生效！可关闭下方“仅对兼容用户 CA 的浏览器解密”以开启全应用 HTTPS 过滤。" else "System CA is trusted! You can turn off \"Browsers-only mode\" below for full-app HTTPS filtering.",
    val sysCaTapCheckHint: String = if (isZh) "进页不自动调用 su。点击“检测 Root 与模块状态”后可一键安装，或直接导出 ZIP 在管理器中刷入。" else "su is not invoked automatically on open. Tap \"Check Root & Module\" to detect, or export the ZIP to flash manually.",
    val sysCaNotRootedHint: String = if (isZh) "未检测到可用 Root 权限。仍可导出模块 ZIP 在 Magisk / KernelSU (SukiSU) / APatch 中手动刷入。" else "Root access not detected. You can still export the module ZIP for manual flashing in Magisk / KernelSU (SukiSU) / APatch.",
    val sysCaRebootTitle: String = if (isZh) "重启设备以生效？" else "Reboot to apply changes?",
    val sysCaRebootBody: String = if (isZh) "模块变更需要重启 Android 才能更新系统受信任证书区（含 Android 14+ Conscrypt APEX）。现在立即重启吗？" else "A reboot is required for Android to apply system certificate store changes (including Android 14+ Conscrypt APEX). Reboot now?",
    val sysCaRebootNow: String = if (isZh) "立即重启" else "Reboot now",
    val sysCaRebootLater: String = if (isZh) "稍后手动重启" else "Later"
) {
    companion object {
        fun forLanguage(lang: String): AppStrings = AppStrings(isZh = lang.startsWith("zh", ignoreCase = true))
    }
}

val LocalAppStrings = staticCompositionLocalOf { AppStrings.forLanguage("zh-CN") }

@Composable
fun appStrings(): AppStrings = LocalAppStrings.current

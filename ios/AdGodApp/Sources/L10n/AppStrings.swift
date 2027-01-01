import AdGodCore
import Foundation

struct AppStrings {
    let language: AppLanguage

    var isZh: Bool { language == .zhCN }

    // Brand
    var brandName: String { "AdGod" }
    var productName: String { "AdGod for iOS" }

    // Tabs
    var tabHome: String { isZh ? "主页" : "Home" }
    var tabProtection: String { isZh ? "防护" : "Protection" }
    var tabActivity: String { isZh ? "日志" : "Activity" }
    var tabStatistics: String { isZh ? "统计" : "Statistics" }
    var tabSettings: String { isZh ? "设置" : "Settings" }

    // Home
    var protectionActive: String { isZh ? "防护已开启" : "Protection Active" }
    var protectionPaused: String { isZh ? "防护已暂停" : "Protection Paused" }
    var tapToPause: String { isZh ? "轻点胶囊开关以暂停或恢复全端防护" : "Tap the pill switch to toggle protection" }
    var moduleSafari: String { isZh ? "Safari 拦截" : "Safari Blocker" }
    var moduleDnsTunnel: String { isZh ? "DNS 隧道" : "DNS Tunnel" }
    var moduleSystemDns: String { isZh ? "系统加密 DNS" : "System DNS" }
    var moduleSecurity: String { isZh ? "浏览安全" : "Security" }
    var todayOverview: String { isZh ? "近 24 小时统计" : "Last 24h Overview" }
    var totalRequests: String { isZh ? "总请求" : "Requests" }
    var totalBlocked: String { isZh ? "已拦截" : "Blocked" }
    var blockRate: String { isZh ? "拦截率" : "Block Rate" }
    var dataSaved: String { isZh ? "节省流量" : "Data Saved" }
    var activeUpstream: String { isZh ? "当前 DNS 上游" : "Active DNS Upstream" }
    var safariRulesCompiled: String { isZh ? "Safari 规则数" : "Safari Rules" }
    var connectedToHome: String { isZh ? "已连接 AdGod Home" : "Connected to AdGod Home" }

    // Protection
    var safariBlockerTitle: String { isZh ? "Safari 内容拦截" : "Safari Content Blocker" }
    var safariBlockerHint: String {
        isZh
            ? "请在 iOS 设置 → Safari 浏览器 → 扩展中启用 AdGod Safari Blocker。"
            : "Enable AdGod Safari Blocker in iOS Settings → Safari → Extensions."
    }
    var safariEnabledInSettings: String { isZh ? "Safari 扩展状态：已启用" : "Safari Extension: Enabled" }
    var safariDisabledInSettings: String { isZh ? "Safari 扩展状态：未在系统设置中开启" : "Safari Extension: Disabled in Settings" }
    var recompileAndReload: String { isZh ? "重新编译并重载 Safari" : "Recompile & Reload Safari" }
    var filterSubscriptions: String { isZh ? "过滤规则订阅" : "Filter Subscriptions" }
    var addSubscription: String { isZh ? "添加订阅" : "Add Subscription" }
    var updateSubscriptions: String { isZh ? "更新远程订阅" : "Update Remote Filters" }
    var userRules: String { isZh ? "自定义规则" : "User Rules" }
    var addRulePlaceholder: String { isZh ? "输入规则，如 ||ads.example.com^" : "Enter rule, e.g. ||ads.example.com^" }
    var siteAllowlist: String { isZh ? "站点白名单" : "Site Allowlist" }
    var allowlistInverted: String { isZh ? "反选模式（仅拦截列表内站点）" : "Inverted Mode (Block listed sites only)" }
    var addDomainPlaceholder: String { isZh ? "输入域名，如 bank.example.com" : "Enter domain, e.g. bank.example.com" }

    var dnsProtectionTitle: String { isZh ? "DNS 防护" : "DNS Protection" }
    var localVpnTunnel: String { isZh ? "本地 VPN DNS 拦截隧道" : "Local VPN DNS Filter Tunnel" }
    var localVpnTunnelDesc: String {
        isZh
            ? "仅接管虚拟 DNS 流量进行本地过滤与实时日志统计，不截断常规业务流量。"
            : "Routes only virtual DNS packets for on-device filtering & logging without slowing regular traffic."
    }
    var systemEncryptedDns: String { isZh ? "系统加密 DNS（免 VPN）" : "System Encrypted DNS (No VPN)" }
    var systemEncryptedDnsDesc: String {
        isZh
            ? "通过 Apple NEDNSSettingsManager 下发原生 DoH/DoT，可与其他 VPN 共存。"
            : "Installs native Apple DoH/DoT DNS profile via NEDNSSettingsManager alongside other VPNs."
    }
    var blockingMode: String { isZh ? "拦截响应模式" : "Blocking Mode" }
    var blockingModeNullIp: String { isZh ? "空地址 (0.0.0.0 / ::)" : "Null IP (0.0.0.0 / ::)" }
    var blockingModeNxdomain: String { "NXDOMAIN" }
    var dnsUpstreamServer: String { isZh ? "上游 DNS 服务器" : "DNS Upstream Server" }
    var dnsFilterLists: String { isZh ? "DNS 过滤列表" : "DNS Filter Lists" }
    var dnsUserRules: String { isZh ? "自定义 DNS 规则" : "DNS User Rules" }
    var allowSelfSignedTls: String { isZh ? "允许局域网自签 TLS 证书" : "Allow LAN Self-Signed TLS" }

    var adGodHomeTitle: String { "AdGod Home" }
    var pasteHomeLink: String { isZh ? "粘贴 adgod://home 链接" : "Paste adgod://home Link" }
    var importHomeFile: String { isZh ? "导入 .adgod-home.json 文件" : "Import .adgod-home.json" }
    var disconnectHome: String { isZh ? "断开 AdGod Home" : "Disconnect AdGod Home" }

    var stealthTitle: String { isZh ? "跟踪保护" : "Tracking Protection" }
    var stealthEnabled: String { isZh ? "启用跟踪保护" : "Enable Tracking Protection" }
    var blockTrackers: String { isZh ? "拦截第三方追踪器" : "Block Third-Party Trackers" }
    var stripTrackingParams: String { isZh ? "移除 URL 追踪参数" : "Strip Tracking Parameters" }
    var sendDnt: String { isZh ? "发送 Do Not Track 请求头" : "Send Do Not Track" }
    var hideReferer: String { isZh ? "隐藏第三方 Referer" : "Hide Referer from Third Parties" }
    var blockWebrtc: String { isZh ? "防止 WebRTC 泄露 IP" : "Block WebRTC IP Leak" }

    // Activity / Filtering Log
    var activityTitle: String { isZh ? "实时过滤日志" : "Filtering Log" }
    var searchDomain: String { isZh ? "搜索域名或公司..." : "Search domain or company..." }
    var filterAll: String { isZh ? "全部" : "All" }
    var filterBlocked: String { isZh ? "已拦截" : "Blocked" }
    var filterAllowed: String { isZh ? "已放行" : "Allowed" }
    var filterThreats: String { isZh ? "威胁" : "Threats" }
    var actionBlock: String { isZh ? "屏蔽" : "Block" }
    var actionAllow: String { isZh ? "放行" : "Allow" }
    var noLogsYet: String {
        isZh
            ? "暂无过滤日志。开启本地 VPN DNS 隧道后即可实时记录解析与拦截情况。"
            : "No filtering events yet. Enable the Local VPN DNS Tunnel to inspect live DNS traffic."
    }

    // Statistics
    var statsTitle: String { isZh ? "拦截统计" : "Statistics" }
    var adsBlocked: String { isZh ? "广告拦截" : "Ads" }
    var trackersBlocked: String { isZh ? "追踪器" : "Trackers" }
    var dnsBlocked: String { isZh ? "DNS 拦截" : "DNS" }
    var threatsBlocked: String { isZh ? "威胁拦截" : "Threats" }
    var timelineTitle: String { isZh ? "拦截趋势时间线" : "Blocking Timeline" }
    var topBlockedDomains: String { isZh ? "拦截最多域名" : "Top Blocked Domains" }
    var topCompanies: String { isZh ? "主要归属公司" : "Top Companies" }
    var clearStats: String { isZh ? "清空统计数据" : "Clear Statistics" }
    var clearStatsConfirm: String { isZh ? "确定要清空所有本地统计与过滤日志吗？" : "Clear all local statistics and filtering logs?" }

    // Settings
    var settingsTitle: String { isZh ? "设置" : "Settings" }
    var generalSection: String { isZh ? "通用" : "General" }
    var themeLabel: String { isZh ? "外观主题" : "Appearance" }
    var themeSystem: String { isZh ? "跟随系统" : "System" }
    var themeLight: String { isZh ? "浅色" : "Light" }
    var themeDark: String { isZh ? "深色" : "Dark" }
    var languageLabel: String { isZh ? "语言" : "Language" }

    var webdavSection: String { isZh ? "WebDAV 云端备份与双向同步" : "WebDAV Cloud Backup & Smart Sync" }
    var webdavEnable: String { isZh ? "启用 WebDAV" : "Enable WebDAV" }
    var webdavServerUrl: String { isZh ? "服务器地址 (http/https)" : "Server URL (http/https)" }
    var webdavUsername: String { isZh ? "用户名" : "Username" }
    var webdavPassword: String { isZh ? "密码" : "Password" }
    var webdavRemoteDir: String { isZh ? "远程目录" : "Remote Directory" }
    var webdavEncPassword: String { isZh ? "端到端加密密码（可选）" : "E2E Encryption Password (Optional)" }
    var webdavTestConn: String { isZh ? "测试连接" : "Test Connection" }

    var smartSyncTitle: String { isZh ? "双向智能同步" : "Bidirectional Smart Sync" }
    var autoSyncToggle: String { isZh ? "后台定时与变更防抖自动同步" : "Auto Sync (Periodic & On Change)" }
    var syncIntervalMin: String { isZh ? "同步间隔（分钟）" : "Sync Interval (Minutes)" }
    var syncScopeTitle: String { isZh ? "同步内容范围（7 项）" : "Sync Scope (7 Categories)" }
    var scopeSubscriptions: String { isZh ? "过滤规则订阅" : "Filter Subscriptions" }
    var scopeUserRules: String { isZh ? "用户自定义规则" : "User Rules" }
    var scopeAllowlist: String { isZh ? "站点白名单" : "Site Allowlist" }
    var scopeDnsFilters: String { isZh ? "DNS 过滤列表" : "DNS Filter Lists" }
    var scopeDnsUserRules: String { isZh ? "自定义 DNS 规则" : "DNS User Rules" }
    var scopeDnsUpstreams: String { isZh ? "DNS 上游（默认关闭，防局域网环路）" : "DNS Upstreams (Off by default)" }
    var scopeStealth: String { isZh ? "跟踪保护配置" : "Tracking Protection" }
    var syncNow: String { isZh ? "立即同步" : "Sync Now" }
    var resetBaseline: String { isZh ? "重置同步基线" : "Reset Sync Baseline" }
    var resetBaselineConfirm: String {
        isZh
            ? "仅清空本机同步基线（不删除云端文件），下次同步将按新设备防复活策略合并。"
            : "Clears only local sync baseline (remote files remain untouched). Next sync uses anti-resurrection merge."
    }

    var snapshotBackupTitle: String { isZh ? "历史快照备份" : "Snapshot Backups" }
    var autoBackupToggle: String { isZh ? "自动定时快照备份" : "Auto Scheduled Backup" }
    var maxBackupsLabel: String { isZh ? "保留份数（仅清理 iOS 备份）" : "Retention (iOS backups only)" }
    var backupNow: String { isZh ? "立即备份" : "Backup Now" }
    var refreshList: String { isZh ? "刷新列表" : "Refresh List" }
    var restoreAction: String { isZh ? "恢复" : "Restore" }
    var deleteAction: String { isZh ? "删除" : "Delete" }
    var restoreConfirmTitle: String { isZh ? "确认恢复此备份？" : "Restore this backup?" }
    var restoreConfirmMsg: String {
        isZh
            ? "将覆盖当前规则与过滤配置，但自动保留本机 WebDAV 凭据、VPN/DNS 隧道开关与 AdGod Home 连接。"
            : "Replaces filtering configuration while preserving local WebDAV credentials, VPN/DNS profile settings, and AdGod Home connection."
    }
    var deleteConfirmTitle: String { isZh ? "确认删除云端备份？" : "Delete remote backup?" }
    var decryptionPasswordTitle: String { isZh ? "需要加密密码" : "Encryption Password Required" }
    var decryptionPasswordHint: String {
        isZh
            ? "远端存在加密文件，请输入解密密码（不会创建明文分叉）。"
            : "Remote file is encrypted. Enter your encryption password (no plaintext fork will be created)."
    }

    var configPortability: String { isZh ? "跨端配置互导（Schema v1）" : "Config Import / Export (Schema v1)" }
    var exportConfig: String { isZh ? "导出配置 (.json)" : "Export Config (.json)" }
    var importConfig: String { isZh ? "导入配置 / Home 文件 (.json)" : "Import Config / Home File (.json)" }
    var aboutSection: String { isZh ? "关于" : "About" }
    var versionLabel: String { isZh ? "版本" : "Version" }
    var buildLabel: String { isZh ? "构建号" : "Build" }

    // Home Import Modal
    var homeImportTitle: String { isZh ? "确认接入 AdGod Home" : "Confirm AdGod Home Import" }
    var homeImportSubtitle: String {
        isZh
            ? "出于安全策略，请核对以下服务器与 DNS 端点信息，确认后才会写入并生效。"
            : "For your security, review the endpoints below before applying changes."
    }
    var homeImportSyncRulesToggle: String {
        isZh
            ? "同时从 AdGod Home 拉取并合并过滤规则（Schema v1）"
            : "Also fetch & merge filter rules from AdGod Home (Schema v1)"
    }
    var confirmAndApply: String { isZh ? "确认并应用" : "Confirm & Apply" }
    var cancel: String { isZh ? "取消" : "Cancel" }
    var confirm: String { isZh ? "确认" : "Confirm" }
    var add: String { isZh ? "添加" : "Add" }
    var save: String { isZh ? "保存" : "Save" }
    var close: String { isZh ? "关闭" : "Close" }

    func formatBytes(_ bytes: Int64) -> String {
        let d = Double(max(0, bytes))
        if d < 1024 { return "\(bytes) B" }
        if d < 1024 * 1024 { return String(format: "%.1f KB", d / 1024.0) }
        if d < 1024 * 1024 * 1024 { return String(format: "%.2f MB", d / (1024.0 * 1024.0)) }
        return String(format: "%.2f GB", d / (1024.0 * 1024.0 * 1024.0))
    }
}

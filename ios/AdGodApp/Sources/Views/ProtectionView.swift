import AdGodCore
import NetworkExtension
import SwiftUI
import UniformTypeIdentifiers

struct ProtectionView: View {
    @EnvironmentObject private var appState: AppState
    @Environment(\.colorScheme) private var scheme

    @State private var newUserRule = ""
    @State private var newAllowlistDomain = ""
    @State private var newDnsUserRule = ""
    @State private var showAddSubscription = false
    @State private var newSubName = ""
    @State private var newSubUrl = ""

    @State private var showPasteHomeLink = false
    @State private var pastedHomeLink = ""
    @State private var showImportHomeFile = false

    var body: some View {
        let s = appState.strings

        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 14) {
                    safariSection(s)
                    dnsSection(s)
                    adGodHomeSection(s)
                    stealthSection(s)
                }
                .padding(.horizontal, 16)
                .padding(.vertical, 12)
            }
            .background(AdGodColors.canvas(scheme))
            .navigationTitle(s.tabProtection)
            .navigationBarTitleDisplayMode(.large)
            .fileImporter(
                isPresented: $showImportHomeFile,
                allowedContentTypes: [.json],
                allowsMultipleSelection: false
            ) { result in
                if case .success(let urls) = result, let url = urls.first {
                    appState.handleImportedFileURL(url)
                }
            }
            .sheet(isPresented: $showAddSubscription) {
                addSubscriptionSheet(s)
            }
            .sheet(isPresented: $showPasteHomeLink) {
                pasteHomeLinkSheet(s)
            }
        }
    }

    // MARK: - Safari Content Blocker

    private func safariSection(_ s: AppStrings) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            SectionHeaderLabel(title: s.safariBlockerTitle)

            FlatCard {
                VStack(alignment: .leading, spacing: 12) {
                    Group {
                        Toggle(isOn: Binding(
                            get: { appState.settings.safari.enabled },
                            set: { val in
                                appState.settings.safari.enabled = val
                                appState.saveSettings(triggerDebouncedSync: false)
                                Task { await appState.reloadSafariBlocker(showToast: false) }
                            }
                        )) {
                            Label(s.safariBlockerTitle, systemImage: "safari")
                                .font(.subheadline.weight(.semibold))
                                .foregroundColor(AdGodColors.textPrimary(scheme))
                        }
                        .tint(AdGodColors.primary)

                        HStack(spacing: 8) {
                            Circle()
                                .fill(appState.safariExtensionEnabled ? AdGodColors.primary : AdGodColors.blockedTracker)
                                .frame(width: 8, height: 8)
                            Text(appState.safariExtensionEnabled ? s.safariEnabledInSettings : s.safariDisabledInSettings)
                                .font(.caption)
                                .foregroundColor(AdGodColors.textSecondary(scheme))
                            Spacer()
                            Text("\(appState.settings.safari.compiledRuleCount)")
                                .font(.caption.bold())
                                .foregroundColor(AdGodColors.primary)
                        }

                        Text(s.safariBlockerHint)
                            .font(.caption2)
                            .foregroundColor(AdGodColors.textSecondary(scheme))

                        HStack(spacing: 10) {
                            Button {
                                Task { await appState.reloadSafariBlocker(showToast: true) }
                            } label: {
                                HStack(spacing: 6) {
                                    if appState.isReloadingSafari {
                                        ProgressView().scaleEffect(0.8)
                                    } else {
                                        Image(systemName: "arrow.clockwise")
                                    }
                                    Text(s.recompileAndReload)
                                        .font(.caption.weight(.semibold))
                                }
                                .frame(maxWidth: .infinity)
                                .padding(.vertical, 9)
                                .background(AdGodColors.primary)
                                .foregroundColor(.white)
                                .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                            }
                            .disabled(appState.isReloadingSafari)

                            Button {
                                Task { await appState.updateRemoteFilters() }
                            } label: {
                                HStack(spacing: 6) {
                                    if appState.isUpdatingFilters {
                                        ProgressView().scaleEffect(0.8)
                                    } else {
                                        Image(systemName: "arrow.down.circle")
                                    }
                                    Text(s.updateSubscriptions)
                                        .font(.caption.weight(.semibold))
                                }
                                .frame(maxWidth: .infinity)
                                .padding(.vertical, 9)
                                .background(AdGodColors.surface(scheme))
                                .foregroundColor(AdGodColors.textPrimary(scheme))
                                .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                            }
                            .disabled(appState.isUpdatingFilters)
                        }
                    }

                    HairlineDivider()

                    // Filter Subscriptions
                    Group {
                        HStack {
                            Text(s.filterSubscriptions)
                                .font(.subheadline.weight(.semibold))
                                .foregroundColor(AdGodColors.textPrimary(scheme))
                            Spacer()
                            Button {
                                showAddSubscription = true
                            } label: {
                                Label(s.addSubscription, systemImage: "plus.circle")
                                    .font(.caption.weight(.semibold))
                                    .foregroundColor(AdGodColors.primary)
                            }
                        }

                        ForEach(appState.settings.adBlocker.subscriptions.indices, id: \.self) { idx in
                            let sub = appState.settings.adBlocker.subscriptions[idx]
                            HStack {
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(sub.name)
                                        .font(.subheadline)
                                        .foregroundColor(AdGodColors.textPrimary(scheme))
                                    Text(sub.url)
                                        .font(.caption2)
                                        .foregroundColor(AdGodColors.textSecondary(scheme))
                                        .lineLimit(1)
                                }
                                Spacer()
                                Toggle("", isOn: Binding(
                                    get: { appState.settings.adBlocker.subscriptions[idx].enabled },
                                    set: { val in
                                        appState.settings.adBlocker.subscriptions[idx].enabled = val
                                        appState.saveSettings(triggerDebouncedSync: true)
                                        Task { await appState.reloadSafariBlocker(showToast: false) }
                                    }
                                ))
                                .labelsHidden()
                                .tint(AdGodColors.primary)
                            }
                            if idx < appState.settings.adBlocker.subscriptions.count - 1 {
                                HairlineDivider()
                            }
                        }
                    }

                    HairlineDivider()

                    // User Rules
                    Group {
                        Text(s.userRules)
                            .font(.subheadline.weight(.semibold))
                            .foregroundColor(AdGodColors.textPrimary(scheme))

                        HStack(spacing: 8) {
                            TextField(s.addRulePlaceholder, text: $newUserRule)
                                .textInputAutocapitalization(.never)
                                .autocorrectionDisabled(true)
                                .font(.subheadline)
                                .padding(.horizontal, 10)
                                .padding(.vertical, 8)
                                .background(AdGodColors.surface(scheme))
                                .clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
                            Button(s.add) {
                                let trimmed = newUserRule.trimmingCharacters(in: .whitespacesAndNewlines)
                                guard !trimmed.isEmpty else { return }
                                appState.settings.adBlocker.userRules.insert(UserRule(rule: trimmed, enabled: true), at: 0)
                                newUserRule = ""
                                appState.saveSettings(triggerDebouncedSync: true)
                                Task { await appState.reloadSafariBlocker(showToast: false) }
                            }
                            .font(.subheadline.weight(.semibold))
                            .foregroundColor(AdGodColors.primary)
                        }

                        ForEach(appState.settings.adBlocker.userRules) { rule in
                            HStack(spacing: 8) {
                                Text(rule.rule)
                                    .font(.caption.monospaced())
                                    .foregroundColor(rule.enabled ? AdGodColors.textPrimary(scheme) : AdGodColors.textSecondary(scheme))
                                    .lineLimit(1)
                                Spacer()
                                Button {
                                    appState.settings.adBlocker.userRules.removeAll(where: { $0.id == rule.id })
                                    appState.saveSettings(triggerDebouncedSync: true)
                                    Task { await appState.reloadSafariBlocker(showToast: false) }
                                } label: {
                                    Image(systemName: "trash")
                                        .font(.caption)
                                        .foregroundColor(AdGodColors.blockedAd)
                                }
                            }
                        }
                    }

                    HairlineDivider()

                    // Site Allowlist
                    Group {
                        Text(s.siteAllowlist)
                            .font(.subheadline.weight(.semibold))
                            .foregroundColor(AdGodColors.textPrimary(scheme))

                        Toggle(isOn: Binding(
                            get: { appState.settings.adBlocker.allowlistInverted },
                            set: { val in
                                appState.settings.adBlocker.allowlistInverted = val
                                appState.saveSettings(triggerDebouncedSync: true)
                                Task { await appState.reloadSafariBlocker(showToast: false) }
                            }
                        )) {
                            Text(s.allowlistInverted)
                                .font(.caption)
                                .foregroundColor(AdGodColors.textSecondary(scheme))
                        }
                        .tint(AdGodColors.primary)

                        HStack(spacing: 8) {
                            TextField(s.addDomainPlaceholder, text: $newAllowlistDomain)
                                .textInputAutocapitalization(.never)
                                .autocorrectionDisabled(true)
                                .font(.subheadline)
                                .padding(.horizontal, 10)
                                .padding(.vertical, 8)
                                .background(AdGodColors.surface(scheme))
                                .clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
                            Button(s.add) {
                                let clean = newAllowlistDomain.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
                                guard !clean.isEmpty else { return }
                                if !appState.settings.adBlocker.allowlist.contains(clean) {
                                    appState.settings.adBlocker.allowlist.append(clean)
                                }
                                newAllowlistDomain = ""
                                appState.saveSettings(triggerDebouncedSync: true)
                                Task { await appState.reloadSafariBlocker(showToast: false) }
                            }
                            .font(.subheadline.weight(.semibold))
                            .foregroundColor(AdGodColors.primary)
                        }

                        ForEach(appState.settings.adBlocker.allowlist, id: \.self) { domain in
                            HStack {
                                Text(domain)
                                    .font(.caption.monospaced())
                                    .foregroundColor(AdGodColors.textPrimary(scheme))
                                Spacer()
                                Button {
                                    appState.settings.adBlocker.allowlist.removeAll(where: { $0 == domain })
                                    appState.saveSettings(triggerDebouncedSync: true)
                                    Task { await appState.reloadSafariBlocker(showToast: false) }
                                } label: {
                                    Image(systemName: "xmark.circle.fill")
                                        .font(.caption)
                                        .foregroundColor(AdGodColors.textSecondary(scheme))
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // MARK: - DNS Protection (Dual Mode: Local VPN Tunnel + System Encrypted DNS)

    private func dnsSection(_ s: AppStrings) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            SectionHeaderLabel(title: s.dnsProtectionTitle)

            FlatCard {
                VStack(alignment: .leading, spacing: 12) {
                    // Dual Modes: Local VPN Tunnel + System Encrypted DNS
                    Group {
                        Toggle(isOn: Binding(
                            get: { appState.settings.dns.tunnelEnabled },
                            set: { val in
                                Task { await appState.applyTunnelToggle(val) }
                            }
                        )) {
                            VStack(alignment: .leading, spacing: 2) {
                                HStack(spacing: 6) {
                                    Text(s.localVpnTunnel)
                                        .font(.subheadline.weight(.semibold))
                                        .foregroundColor(AdGodColors.textPrimary(scheme))
                                    Text(vpnStatusLabel(appState.tunnelStatus))
                                        .font(.caption2.bold())
                                        .padding(.horizontal, 6)
                                        .padding(.vertical, 2)
                                        .background(appState.tunnelStatus == .connected ? AdGodColors.primary.opacity(0.16) : AdGodColors.surface(scheme))
                                        .foregroundColor(appState.tunnelStatus == .connected ? AdGodColors.primary : AdGodColors.textSecondary(scheme))
                                        .clipShape(Capsule())
                                }
                                Text(s.localVpnTunnelDesc)
                                    .font(.caption2)
                                    .foregroundColor(AdGodColors.textSecondary(scheme))
                            }
                        }
                        .tint(AdGodColors.primary)

                        HairlineDivider()

                        Toggle(isOn: Binding(
                            get: { appState.settings.dns.systemDnsProfileEnabled },
                            set: { val in
                                appState.settings.dns.systemDnsProfileEnabled = val
                                Task { await appState.applySystemDnsProfile(showToast: true) }
                            }
                        )) {
                            VStack(alignment: .leading, spacing: 2) {
                                Text(s.systemEncryptedDns)
                                    .font(.subheadline.weight(.semibold))
                                    .foregroundColor(AdGodColors.textPrimary(scheme))
                                Text(s.systemEncryptedDnsDesc)
                                    .font(.caption2)
                                    .foregroundColor(AdGodColors.textSecondary(scheme))
                            }
                        }
                        .tint(AdGodColors.primary)
                    }

                    HairlineDivider()

                    // Upstream & Blocking Options
                    Group {
                        VStack(alignment: .leading, spacing: 6) {
                            Text(s.dnsUpstreamServer)
                                .font(.caption.weight(.semibold))
                                .foregroundColor(AdGodColors.textSecondary(scheme))
                            Picker(s.dnsUpstreamServer, selection: Binding(
                                get: { appState.settings.dns.activeUpstreamId },
                                set: { val in
                                    appState.settings.dns.activeUpstreamId = val
                                    appState.saveSettings(triggerDebouncedSync: false)
                                    if appState.settings.dns.systemDnsProfileEnabled {
                                        Task { await appState.applySystemDnsProfile(showToast: false) }
                                    }
                                }
                            )) {
                                ForEach(appState.settings.dns.upstreams) { upstream in
                                    Text("\(upstream.name) (\(upstream.proto.uppercased()))")
                                        .tag(upstream.id)
                                }
                            }
                            .pickerStyle(.menu)

                            if let active = appState.settings.dns.activeUpstream {
                                Text(active.endpoint)
                                    .font(.caption2.monospaced())
                                    .foregroundColor(AdGodColors.textSecondary(scheme))
                                    .lineLimit(2)
                            }
                        }

                        HairlineDivider()

                        HStack {
                            Text(s.blockingMode)
                                .font(.subheadline)
                                .foregroundColor(AdGodColors.textPrimary(scheme))
                            Spacer()
                            Picker(s.blockingMode, selection: Binding(
                                get: { appState.settings.dns.blockingMode },
                                set: { val in
                                    appState.settings.dns.blockingMode = val
                                    appState.saveSettings(triggerDebouncedSync: false)
                                }
                            )) {
                                Text(s.blockingModeNullIp).tag(DnsBlockingMode.nullIp)
                                Text(s.blockingModeNxdomain).tag(DnsBlockingMode.nxdomain)
                            }
                            .pickerStyle(.menu)
                        }

                        Toggle(isOn: Binding(
                            get: { appState.settings.dns.allowInsecureTls },
                            set: { val in
                                appState.settings.dns.allowInsecureTls = val
                                appState.saveSettings(triggerDebouncedSync: false)
                            }
                        )) {
                            Text(s.allowSelfSignedTls)
                                .font(.subheadline)
                                .foregroundColor(AdGodColors.textPrimary(scheme))
                        }
                        .tint(AdGodColors.primary)
                    }

                    HairlineDivider()

                    // DNS Filter Lists
                    Group {
                        Text(s.dnsFilterLists)
                            .font(.subheadline.weight(.semibold))
                            .foregroundColor(AdGodColors.textPrimary(scheme))

                        ForEach(appState.settings.dns.dnsFilters.indices, id: \.self) { idx in
                            let filter = appState.settings.dns.dnsFilters[idx]
                            HStack {
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(filter.name)
                                        .font(.subheadline)
                                        .foregroundColor(AdGodColors.textPrimary(scheme))
                                    Text(filter.url)
                                        .font(.caption2)
                                        .foregroundColor(AdGodColors.textSecondary(scheme))
                                        .lineLimit(1)
                                }
                                Spacer()
                                Toggle("", isOn: Binding(
                                    get: { appState.settings.dns.dnsFilters[idx].enabled },
                                    set: { val in
                                        appState.settings.dns.dnsFilters[idx].enabled = val
                                        appState.saveSettings(triggerDebouncedSync: true)
                                    }
                                ))
                                .labelsHidden()
                                .tint(AdGodColors.primary)
                            }
                        }
                    }

                    HairlineDivider()

                    // DNS User Rules
                    Group {
                        Text(s.dnsUserRules)
                            .font(.subheadline.weight(.semibold))
                            .foregroundColor(AdGodColors.textPrimary(scheme))

                        HStack(spacing: 8) {
                            TextField(s.addRulePlaceholder, text: $newDnsUserRule)
                                .textInputAutocapitalization(.never)
                                .autocorrectionDisabled(true)
                                .font(.subheadline)
                                .padding(.horizontal, 10)
                                .padding(.vertical, 8)
                                .background(AdGodColors.surface(scheme))
                                .clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
                            Button(s.add) {
                                let trimmed = newDnsUserRule.trimmingCharacters(in: .whitespacesAndNewlines)
                                guard !trimmed.isEmpty else { return }
                                if !appState.settings.dns.dnsUserRules.contains(trimmed) {
                                    appState.settings.dns.dnsUserRules.insert(trimmed, at: 0)
                                }
                                newDnsUserRule = ""
                                appState.saveSettings(triggerDebouncedSync: true)
                            }
                            .font(.subheadline.weight(.semibold))
                            .foregroundColor(AdGodColors.primary)
                        }

                        ForEach(appState.settings.dns.dnsUserRules, id: \.self) { rule in
                            HStack {
                                Text(rule)
                                    .font(.caption.monospaced())
                                    .foregroundColor(AdGodColors.textPrimary(scheme))
                                    .lineLimit(1)
                                Spacer()
                                Button {
                                    appState.settings.dns.dnsUserRules.removeAll(where: { $0 == rule })
                                    appState.saveSettings(triggerDebouncedSync: true)
                                } label: {
                                    Image(systemName: "trash")
                                        .font(.caption)
                                        .foregroundColor(AdGodColors.blockedAd)
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // MARK: - AdGod Home Integration (§6.3)

    private func adGodHomeSection(_ s: AppStrings) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            SectionHeaderLabel(title: s.adGodHomeTitle)

            FlatCard {
                VStack(alignment: .leading, spacing: 12) {
                    if appState.settings.adGodHome.enabled {
                        HStack {
                            VStack(alignment: .leading, spacing: 3) {
                                Text(appState.settings.adGodHome.name)
                                    .font(.subheadline.weight(.semibold))
                                    .foregroundColor(AdGodColors.primary)
                                Text("\(appState.settings.adGodHome.host) · \(appState.settings.adGodHome.preferredProtocol.uppercased()) · \(appState.settings.adGodHome.clientId)")
                                    .font(.caption)
                                    .foregroundColor(AdGodColors.textSecondary(scheme))
                            }
                            Spacer()
                            Button(s.disconnectHome) {
                                appState.disconnectAdGodHome()
                            }
                            .font(.caption.weight(.semibold))
                            .foregroundColor(AdGodColors.blockedAd)
                        }
                        HairlineDivider()
                    }

                    HStack(spacing: 10) {
                        Button {
                            pastedHomeLink = ""
                            showPasteHomeLink = true
                        } label: {
                            Label(s.pasteHomeLink, systemImage: "link")
                                .font(.caption.weight(.semibold))
                                .frame(maxWidth: .infinity)
                                .padding(.vertical, 10)
                                .background(AdGodColors.primary.opacity(0.14))
                                .foregroundColor(AdGodColors.primary)
                                .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                        }

                        Button {
                            showImportHomeFile = true
                        } label: {
                            Label(s.importHomeFile, systemImage: "doc.badge.plus")
                                .font(.caption.weight(.semibold))
                                .frame(maxWidth: .infinity)
                                .padding(.vertical, 10)
                                .background(AdGodColors.surface(scheme))
                                .foregroundColor(AdGodColors.textPrimary(scheme))
                                .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                        }
                    }
                }
            }
        }
    }

    // MARK: - Tracking Protection (Stealth)

    private func stealthSection(_ s: AppStrings) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            SectionHeaderLabel(title: s.stealthTitle)

            FlatCard {
                VStack(spacing: 10) {
                    Group {
                        stealthToggle(s.stealthEnabled, keyPath: \.enabled)
                        HairlineDivider()
                        stealthToggle(s.blockTrackers, keyPath: \.blockTrackers)
                        HairlineDivider()
                        stealthToggle(s.stripTrackingParams, keyPath: \.stripTrackingParams)
                    }
                    HairlineDivider()
                    Group {
                        stealthToggle(s.sendDnt, keyPath: \.sendDnt)
                        HairlineDivider()
                        stealthToggle(s.hideReferer, keyPath: \.hideReferer)
                        HairlineDivider()
                        stealthToggle(s.blockWebrtc, keyPath: \.blockWebrtc)
                    }
                }
            }
        }
    }

    private func stealthToggle(_ title: String, keyPath: WritableKeyPath<StealthSettings, Bool>) -> some View {
        Toggle(isOn: Binding(
            get: { appState.settings.stealth[keyPath: keyPath] },
            set: { val in
                appState.settings.stealth[keyPath: keyPath] = val
                appState.saveSettings(triggerDebouncedSync: true)
                Task { await appState.reloadSafariBlocker(showToast: false) }
            }
        )) {
            Text(title)
                .font(.subheadline)
                .foregroundColor(AdGodColors.textPrimary(scheme))
        }
        .tint(AdGodColors.primary)
    }

    // MARK: - Auxiliary Sheets

    private func addSubscriptionSheet(_ s: AppStrings) -> some View {
        NavigationStack {
            Form {
                TextField(s.isZh ? "名称" : "Name", text: $newSubName)
                TextField("https://...", text: $newSubUrl)
                    .textInputAutocapitalization(.never)
                    .autocorrectionDisabled(true)
                    .keyboardType(.URL)
            }
            .navigationTitle(s.addSubscription)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(s.cancel) { showAddSubscription = false }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button(s.add) {
                        let url = newSubUrl.trimmingCharacters(in: .whitespacesAndNewlines)
                        guard url.lowercased().hasPrefix("http://") || url.lowercased().hasPrefix("https://") else {
                            return
                        }
                        let name = newSubName.trimmingCharacters(in: .whitespacesAndNewlines)
                        let sub = FilterSubscription(
                            id: UUID().uuidString,
                            name: name.isEmpty ? url : name,
                            url: url,
                            category: "custom",
                            enabled: true,
                            builtin: false
                        )
                        appState.settings.adBlocker.subscriptions.append(sub)
                        appState.saveSettings(triggerDebouncedSync: true)
                        newSubName = ""
                        newSubUrl = ""
                        showAddSubscription = false
                        Task { await appState.updateRemoteFilters() }
                    }
                    .fontWeight(.semibold)
                }
            }
        }
    }

    private func pasteHomeLinkSheet(_ s: AppStrings) -> some View {
        NavigationStack {
            VStack(alignment: .leading, spacing: 14) {
                Text(s.isZh ? "粘贴来自 AdGod Home 控制台的 adgod://home?... 链接" : "Paste an adgod://home?... link from AdGod Home")
                    .font(.subheadline)
                    .foregroundColor(AdGodColors.textSecondary(scheme))
                TextEditor(text: $pastedHomeLink)
                    .font(.footnote.monospaced())
                    .frame(height: 120)
                    .padding(8)
                    .background(AdGodColors.surface(scheme))
                    .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                Spacer()
            }
            .padding(16)
            .navigationTitle(s.pasteHomeLink)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(s.cancel) { showPasteHomeLink = false }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button(s.confirm) {
                        let raw = pastedHomeLink
                        showPasteHomeLink = false
                        appState.handleDeepLinkString(raw)
                    }
                    .fontWeight(.semibold)
                    .disabled(pastedHomeLink.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                }
            }
        }
    }

    private func vpnStatusLabel(_ status: NEVPNStatus) -> String {
        switch status {
        case .connected: return appState.strings.isZh ? "运行中" : "Active"
        case .connecting, .reasserting: return appState.strings.isZh ? "连接中" : "Connecting"
        case .disconnecting: return appState.strings.isZh ? "停止中" : "Stopping"
        default: return appState.strings.isZh ? "未连接" : "Off"
        }
    }
}

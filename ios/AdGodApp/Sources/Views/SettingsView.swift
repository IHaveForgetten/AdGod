import AdGodCore
import SwiftUI
import UniformTypeIdentifiers

struct SettingsView: View {
    @EnvironmentObject private var appState: AppState
    @Environment(\.colorScheme) private var scheme

    @State private var showExporter = false
    @State private var exportDocument = AdGodJsonDocument(data: Data())
    @State private var showImporter = false

    var body: some View {
        let s = appState.strings

        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 14) {
                    // General (Theme & Language)
                    SectionHeaderLabel(title: s.generalSection)
                    FlatCard {
                        VStack(spacing: 12) {
                            HStack {
                                Label(s.themeLabel, systemImage: "paintbrush")
                                    .font(.subheadline)
                                    .foregroundColor(AdGodColors.textPrimary(scheme))
                                Spacer()
                                Picker(s.themeLabel, selection: Binding(
                                    get: { appState.settings.general.theme },
                                    set: { val in
                                        appState.settings.general.theme = val
                                        appState.saveSettings(triggerDebouncedSync: false)
                                    }
                                )) {
                                    Text(s.themeSystem).tag(ThemeMode.system)
                                    Text(s.themeLight).tag(ThemeMode.light)
                                    Text(s.themeDark).tag(ThemeMode.dark)
                                }
                                .pickerStyle(.menu)
                            }

                            HairlineDivider()

                            HStack {
                                Label(s.languageLabel, systemImage: "globe")
                                    .font(.subheadline)
                                    .foregroundColor(AdGodColors.textPrimary(scheme))
                                Spacer()
                                Picker(s.languageLabel, selection: Binding(
                                    get: { appState.settings.general.language },
                                    set: { val in
                                        appState.settings.general.language = val
                                        appState.saveSettings(triggerDebouncedSync: false)
                                    }
                                )) {
                                    Text("简体中文").tag(AppLanguage.zhCN)
                                    Text("English").tag(AppLanguage.enUS)
                                }
                                .pickerStyle(.menu)
                            }
                        }
                    }

                    // WebDAV Smart Sync & Snapshot Backup (§10 & §11)
                    WebDavSectionView()

                    // Cross-Platform Config Portability (§4 & §6.3)
                    SectionHeaderLabel(title: s.configPortability)
                    FlatCard {
                        HStack(spacing: 10) {
                            Button {
                                exportDocument = appState.makeExportJsonDocument()
                                showExporter = true
                            } label: {
                                Label(s.exportConfig, systemImage: "square.and.arrow.up")
                                    .font(.caption.weight(.semibold))
                                    .frame(maxWidth: .infinity)
                                    .padding(.vertical, 10)
                                    .background(AdGodColors.primary.opacity(0.14))
                                    .foregroundColor(AdGodColors.primary)
                                    .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                            }

                            Button {
                                showImporter = true
                            } label: {
                                Label(s.importConfig, systemImage: "square.and.arrow.down")
                                    .font(.caption.weight(.semibold))
                                    .frame(maxWidth: .infinity)
                                    .padding(.vertical, 10)
                                    .background(AdGodColors.surface(scheme))
                                    .foregroundColor(AdGodColors.textPrimary(scheme))
                                    .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                            }
                        }
                    }

                    // About Section
                    SectionHeaderLabel(title: s.aboutSection)
                    FlatCard {
                        VStack(spacing: 10) {
                            HStack(spacing: 12) {
                                Image("AdGodLogo")
                                    .resizable()
                                    .scaledToFit()
                                    .frame(width: 40, height: 40)
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(AdGodConstants.productName)
                                        .font(.headline)
                                        .foregroundColor(AdGodColors.textPrimary(scheme))
                                    Text("iOS 16+ · Safari Content Blocker · NetworkExtension")
                                        .font(.caption)
                                        .foregroundColor(AdGodColors.textSecondary(scheme))
                                }
                                Spacer()
                            }
                            HairlineDivider()
                            HStack {
                                Text(s.versionLabel)
                                    .font(.subheadline)
                                    .foregroundColor(AdGodColors.textSecondary(scheme))
                                Spacer()
                                Text("\(AdGodConstants.appVersion) (\(AdGodConstants.buildNumber))")
                                    .font(.subheadline.weight(.medium))
                                    .foregroundColor(AdGodColors.textPrimary(scheme))
                            }
                        }
                    }
                }
                .padding(.horizontal, 16)
                .padding(.vertical, 12)
            }
            .background(AdGodColors.canvas(scheme))
            .navigationTitle(s.settingsTitle)
            .navigationBarTitleDisplayMode(.large)
            .fileExporter(
                isPresented: $showExporter,
                document: exportDocument,
                contentType: .json,
                defaultFilename: "adgod-config-ios-v1"
            ) { result in
                if case .success = result {
                    appState.showToast(s.isZh ? "已导出 Schema v1 配置文件" : "Exported Schema v1 configuration")
                } else if case .failure(let error) = result {
                    appState.showToast(error.localizedDescription, isError: true)
                }
            }
            .fileImporter(
                isPresented: $showImporter,
                allowedContentTypes: [.json],
                allowsMultipleSelection: false
            ) { result in
                if case .success(let urls) = result, let url = urls.first {
                    appState.handleImportedFileURL(url)
                }
            }
        }
    }
}

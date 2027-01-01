import AdGodCore
import SwiftUI

@main
struct AdGodApp: App {
    @StateObject private var appState = AppState()

    var body: some Scene {
        WindowGroup {
            ContentView()
                .environmentObject(appState)
                .preferredColorScheme(appState.settings.general.theme.swiftUIColorScheme)
                .tint(AdGodColors.primary)
                .onOpenURL { url in
                    appState.handleIncomingURL(url)
                }
        }
    }
}

import AdGodCore
import SwiftUI

enum AdGodColors {
    // Brand accent (#67B279 / #589968)
    static let primary = Color(red: 103.0 / 255.0, green: 178.0 / 255.0, blue: 121.0 / 255.0)
    static let primaryDeep = Color(red: 88.0 / 255.0, green: 153.0 / 255.0, blue: 104.0 / 255.0)

    // Semantic colors (PROTOCOL §2)
    static let blockedAd = Color(red: 224.0 / 255.0, green: 90.0 / 255.0, blue: 71.0 / 255.0) // #E05A47
    static let blockedTracker = Color(red: 229.0 / 255.0, green: 154.0 / 255.0, blue: 56.0 / 255.0) // #E59A38
    static let blockedDns = primary // #67B279
    static let blockedThreat = Color(red: 167.0 / 255.0, green: 139.0 / 255.0, blue: 250.0 / 255.0) // #A78BFA

    // Adaptive surfaces (PROTOCOL §2)
    static func canvas(_ scheme: ColorScheme) -> Color {
        scheme == .dark
            ? Color(red: 27.0 / 255.0, green: 29.0 / 255.0, blue: 32.0 / 255.0) // #1B1D20
            : Color.white // #FFFFFF
    }

    static func surface(_ scheme: ColorScheme) -> Color {
        scheme == .dark
            ? Color(red: 39.0 / 255.0, green: 42.0 / 255.0, blue: 47.0 / 255.0) // #272A2F
            : Color(red: 244.0 / 255.0, green: 245.0 / 255.0, blue: 246.0 / 255.0) // #F4F5F6
    }

    static func card(_ scheme: ColorScheme) -> Color {
        scheme == .dark
            ? Color(red: 34.0 / 255.0, green: 37.0 / 255.0, blue: 42.0 / 255.0)
            : Color.white
    }

    static func divider(_ scheme: ColorScheme) -> Color {
        scheme == .dark
            ? Color(red: 45.0 / 255.0, green: 49.0 / 255.0, blue: 54.0 / 255.0) // #2D3136
            : Color(red: 239.0 / 255.0, green: 239.0 / 255.0, blue: 239.0 / 255.0) // #EFEFEF
    }

    static func textPrimary(_ scheme: ColorScheme) -> Color {
        scheme == .dark
            ? Color(red: 243.0 / 255.0, green: 244.0 / 255.0, blue: 246.0 / 255.0) // #F3F4F6
            : Color(red: 34.0 / 255.0, green: 36.0 / 255.0, blue: 38.0 / 255.0) // #222426
    }

    static func textSecondary(_ scheme: ColorScheme) -> Color {
        scheme == .dark
            ? Color(red: 156.0 / 255.0, green: 163.0 / 255.0, blue: 175.0 / 255.0) // #9CA3AF
            : Color(red: 107.0 / 255.0, green: 114.0 / 255.0, blue: 128.0 / 255.0) // #6B7280
    }
}

extension ThemeMode {
    var swiftUIColorScheme: ColorScheme? {
        switch self {
        case .system: return nil
        case .light: return .light
        case .dark: return .dark
        }
    }
}

struct HairlineDivider: View {
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        Rectangle()
            .fill(AdGodColors.divider(scheme))
            .frame(height: 1)
    }
}

struct FlatCard<Content: View>: View {
    @Environment(\.colorScheme) private var scheme
    let content: Content

    init(@ViewBuilder content: () -> Content) {
        self.content = content()
    }

    var body: some View {
        content
            .padding(16)
            .background(AdGodColors.card(scheme))
            .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
            .overlay(
                RoundedRectangle(cornerRadius: 16, style: .continuous)
                    .stroke(AdGodColors.divider(scheme), lineWidth: 1)
            )
    }
}

struct SectionHeaderLabel: View {
    @Environment(\.colorScheme) private var scheme
    let title: String

    var body: some View {
        Text(title)
            .font(.footnote.weight(.semibold))
            .foregroundColor(AdGodColors.textSecondary(scheme))
            .textCase(.uppercase)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, 4)
            .padding(.top, 8)
    }
}

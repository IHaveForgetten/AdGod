import Foundation

public enum BuiltinAssets {
    public static func loadResource(named name: String, extension ext: String = "txt") -> String {
        guard let url = Bundle.module.url(forResource: name, withExtension: ext),
              let content = try? String(contentsOf: url, encoding: .utf8)
        else {
            return ""
        }
        return content
    }

    public static func starterFiltersText() -> String {
        loadResource(named: "starter_filters")
    }

    public static func starterDnsFiltersText() -> String {
        loadResource(named: "starter_dns_filters")
    }

    public static func starterThreatsText() -> String {
        loadResource(named: "starter_threats")
    }

    public static func loadBuiltinURL(_ urlString: String) -> String? {
        let lower = urlString.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        switch lower {
        case "builtin://starter_filters.txt":
            return starterFiltersText()
        case "builtin://starter_dns_filters.txt":
            return starterDnsFiltersText()
        case "builtin://starter_threats.txt":
            return starterThreatsText()
        default:
            return nil
        }
    }
}

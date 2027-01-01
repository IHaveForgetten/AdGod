import Foundation

public struct SafariBlockerTrigger: Codable, Equatable, Sendable {
    public var urlFilter: String
    public var urlFilterIsCaseSensitive: Bool?
    public var ifDomain: [String]?
    public var unlessDomain: [String]?
    public var resourceType: [String]?
    public var loadType: [String]?

    enum CodingKeys: String, CodingKey {
        case urlFilter = "url-filter"
        case urlFilterIsCaseSensitive = "url-filter-is-case-sensitive"
        case ifDomain = "if-domain"
        case unlessDomain = "unless-domain"
        case resourceType = "resource-type"
        case loadType = "load-type"
    }

    public init(
        urlFilter: String,
        urlFilterIsCaseSensitive: Bool? = nil,
        ifDomain: [String]? = nil,
        unlessDomain: [String]? = nil,
        resourceType: [String]? = nil,
        loadType: [String]? = nil
    ) {
        self.urlFilter = urlFilter
        self.urlFilterIsCaseSensitive = urlFilterIsCaseSensitive
        self.ifDomain = ifDomain
        self.unlessDomain = unlessDomain
        self.resourceType = resourceType
        self.loadType = loadType
    }
}

public struct SafariBlockerAction: Codable, Equatable, Sendable {
    public var type: String
    public var selector: String?

    public init(type: String, selector: String? = nil) {
        self.type = type
        self.selector = selector
    }
}

public struct SafariBlockerRule: Codable, Equatable, Sendable {
    public var trigger: SafariBlockerTrigger
    public var action: SafariBlockerAction

    public init(trigger: SafariBlockerTrigger, action: SafariBlockerAction) {
        self.trigger = trigger
        self.action = action
    }
}

public struct ContentBlockerCompilationResult: Equatable, Sendable {
    public let rules: [SafariBlockerRule]
    public let jsonData: Data
    public let totalInputLines: Int
    public let truncatedCount: Int
    public let skippedCount: Int

    public init(
        rules: [SafariBlockerRule],
        jsonData: Data,
        totalInputLines: Int,
        truncatedCount: Int,
        skippedCount: Int
    ) {
        self.rules = rules
        self.jsonData = jsonData
        self.totalInputLines = totalInputLines
        self.truncatedCount = truncatedCount
        self.skippedCount = skippedCount
    }
}

/// Converts AdBlock/EasyList filter lists, user rules, allowlist, and tracker protection
/// into strict Apple WebKit Safari Content Blocker JSON (`blockerList.json`).
/// Guarantees:
/// - Non-empty JSON array (minimum 1 valid no-op rule when paused/empty)
/// - Maximum 150,000 rules safety cap
/// - Pure ASCII WebKit-compatible `url-filter` (no `|` disjunctions, no `{m,n}`, no `(?:...)`, no lookarounds)
/// - `if-domain` and `unless-domain` strictly mutually exclusive on every rule
public enum ContentBlockerConverter {
    public static let defaultMaxRules = 150_000

    public static let fallbackNoopRule = SafariBlockerRule(
        trigger: SafariBlockerTrigger(urlFilter: "^https?://adgod-noop\\.invalid/"),
        action: SafariBlockerAction(type: "block")
    )

    public static func fallbackNoopJsonData() -> Data {
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.withoutEscapingSlashes]
        return (try? encoder.encode([fallbackNoopRule]))
            ?? Data("[{\"trigger\":{\"url-filter\":\"^https?://adgod-noop\\\\.invalid/\"},\"action\":{\"type\":\"block\"}}]".utf8)
    }

    private static let trackerProtectionDomains: [String] = [
        "google-analytics.com",
        "googletagmanager.com",
        "scorecardresearch.com",
        "hotjar.com",
        "hotjar.io",
        "mixpanel.com",
        "amplitude.com",
        "segment.io",
        "segment.com",
        "fullstory.com",
        "clarity.ms",
        "hm.baidu.com",
        "cnzz.com",
        "umeng.com",
        "mmstat.com",
        "tajs.qq.com",
        "beacon.qq.com",
        "mon.snssdk.com",
        "log.snssdk.com",
        "sensorsdata.cn",
        "growingio.com",
        "talkingdata.com",
        "mc.yandex.ru",
        "pixel.facebook.com",
        "analytics.tiktok.com",
    ]

    public static func compile(
        settings: AppSettings,
        cachedFilterResolver: (String) -> String? = { _ in nil },
        maxRules: Int = defaultMaxRules
    ) -> ContentBlockerCompilationResult {
        let cap = max(1, min(maxRules, defaultMaxRules))

        guard settings.general.protectionEnabled,
              settings.adBlocker.enabled,
              settings.safari.enabled
        else {
            return makeResult(rules: [fallbackNoopRule], totalInput: 0, truncated: 0, skipped: 0)
        }

        // Inverted allowlist with empty allowlist means block nothing
        let cleanAllowlist = normalizeDomainList(settings.adBlocker.allowlist)
        if settings.adBlocker.allowlistInverted && cleanAllowlist.isEmpty {
            return makeResult(rules: [fallbackNoopRule], totalInput: 0, truncated: 0, skipped: 0)
        }

        var lines: [String] = []
        for sub in settings.adBlocker.subscriptions where sub.enabled {
            let content: String?
            if sub.url.lowercased().hasPrefix("builtin://") {
                content = BuiltinAssets.loadBuiltinURL(sub.url)
            } else {
                content = cachedFilterResolver(sub.id)
            }
            if let text = content, !text.isEmpty {
                text.enumerateLines { line, _ in
                    lines.append(line)
                }
            }
        }

        if settings.stealth.enabled && settings.stealth.blockTrackers {
            for domain in trackerProtectionDomains {
                lines.append("||\(domain)^$third-party")
            }
        }

        for userRule in settings.adBlocker.userRules where userRule.enabled {
            lines.append(userRule.rule)
        }

        return compile(
            ruleLines: lines,
            allowlist: cleanAllowlist,
            allowlistInverted: settings.adBlocker.allowlistInverted,
            maxRules: cap
        )
    }

    public static func compile(
        ruleLines: [String],
        allowlist: [String] = [],
        allowlistInverted: Bool = false,
        maxRules: Int = defaultMaxRules
    ) -> ContentBlockerCompilationResult {
        let cap = max(1, min(maxRules, defaultMaxRules))
        let cleanAllowlist = normalizeDomainList(allowlist)

        if allowlistInverted && cleanAllowlist.isEmpty {
            return makeResult(rules: [fallbackNoopRule], totalInput: ruleLines.count, truncated: 0, skipped: 0)
        }

        var blockRules: [SafariBlockerRule] = []
        var exceptionRules: [SafariBlockerRule] = []
        var cosmeticEntries: [(domains: [String], unlessDomains: [String], selector: String)] = []
        var cosmeticExceptionAll: Set<String> = []
        var cosmeticExceptionBySelector: [String: Set<String>] = [:]
        var skipped = 0

        for rawLine in ruleLines {
            let line = rawLine.trimmingCharacters(in: .whitespacesAndNewlines)
            if line.isEmpty || line.hasPrefix("!") || line.hasPrefix("[") {
                continue
            }
            // Skip extended CSS, scriptlets, and HTML filtering not supported by Safari Content Blocker
            if line.contains("#?#") || line.contains("#%#") || line.contains("$$") || line.contains("$@$") {
                skipped += 1
                continue
            }

            // Cosmetic exception `#@#`
            if let range = line.range(of: "#@#") {
                let domainPart = String(line[..<range.lowerBound]).trimmingCharacters(in: .whitespaces)
                let selector = String(line[range.upperBound...]).trimmingCharacters(in: .whitespaces)
                guard isSafeCssSelector(selector) else {
                    skipped += 1
                    continue
                }
                if domainPart.isEmpty {
                    cosmeticExceptionAll.insert(selector)
                } else {
                    let doms = parseCosmeticDomains(domainPart).positive
                    if doms.isEmpty {
                        cosmeticExceptionAll.insert(selector)
                    } else {
                        var set = cosmeticExceptionBySelector[selector] ?? []
                        for d in doms { set.insert(d) }
                        cosmeticExceptionBySelector[selector] = set
                    }
                }
                continue
            }

            // Cosmetic hiding `##`
            if let range = line.range(of: "##") {
                let domainPart = String(line[..<range.lowerBound]).trimmingCharacters(in: .whitespaces)
                let selector = String(line[range.upperBound...]).trimmingCharacters(in: .whitespaces)
                guard isSafeCssSelector(selector) else {
                    skipped += 1
                    continue
                }
                let parsed = parseCosmeticDomains(domainPart)
                cosmeticEntries.append((parsed.positive, parsed.negative, selector))
                continue
            }

            // Network rule
            if let rule = convertNetworkRule(line) {
                if rule.action.type == "ignore-previous-rules" {
                    exceptionRules.append(rule)
                } else {
                    blockRules.append(rule)
                }
            } else {
                skipped += 1
            }
        }

        // Convert cosmetic entries applying `#@#` exceptions and Safari if-domain/unless-domain mutual exclusion
        var cosmeticRules: [SafariBlockerRule] = []
        for entry in cosmeticEntries {
            if cosmeticExceptionAll.contains(entry.selector) {
                continue
            }
            let exceptDomains = cosmeticExceptionBySelector[entry.selector] ?? []
            if !entry.domains.isEmpty {
                let filtered = entry.domains.filter { !exceptDomains.contains($0) }
                guard !filtered.isEmpty else { continue }
                cosmeticRules.append(SafariBlockerRule(
                    trigger: SafariBlockerTrigger(
                        urlFilter: ".*",
                        ifDomain: filtered.map { "*\($0)" }
                    ),
                    action: SafariBlockerAction(type: "css-display-none", selector: entry.selector)
                ))
            } else {
                var mergedUnless = Set(entry.unlessDomains)
                for d in exceptDomains { mergedUnless.insert(d) }
                let unlessList = mergedUnless.isEmpty ? nil : mergedUnless.sorted().map { "*\($0)" }
                cosmeticRules.append(SafariBlockerRule(
                    trigger: SafariBlockerTrigger(
                        urlFilter: ".*",
                        unlessDomain: unlessList
                    ),
                    action: SafariBlockerAction(type: "css-display-none", selector: entry.selector)
                ))
            }
        }

        // Allowlist override rule (must always be appended last so it overrides preceding block & css rules)
        var tailAllowlistRules: [SafariBlockerRule] = []
        if !cleanAllowlist.isEmpty {
            let safariDomains = cleanAllowlist.map { "*\($0)" }
            if allowlistInverted {
                tailAllowlistRules.append(SafariBlockerRule(
                    trigger: SafariBlockerTrigger(urlFilter: ".*", unlessDomain: safariDomains),
                    action: SafariBlockerAction(type: "ignore-previous-rules")
                ))
            } else {
                tailAllowlistRules.append(SafariBlockerRule(
                    trigger: SafariBlockerTrigger(urlFilter: ".*", ifDomain: safariDomains),
                    action: SafariBlockerAction(type: "ignore-previous-rules")
                ))
            }
        }

        // Deduplicate while preserving evaluation order:
        // 1. block rules -> 2. cosmetic rules -> 3. exception rules -> 4. site allowlist rule
        var dedupedBlock = deduplicate(blockRules)
        var dedupedCosmetic = deduplicate(cosmeticRules)
        var dedupedExceptions = deduplicate(exceptionRules)

        // Reserve space for tailAllowlistRules + exceptionRules so allowlists are never truncated out
        let reservedTail = tailAllowlistRules.count
        let budgetForMain = max(0, cap - reservedTail)
        var combined: [SafariBlockerRule] = []
        var truncated = 0

        let exceptionBudget = min(dedupedExceptions.count, max(0, budgetForMain / 5 + min(dedupedExceptions.count, 500)))
        if dedupedExceptions.count > exceptionBudget {
            truncated += dedupedExceptions.count - exceptionBudget
            dedupedExceptions = Array(dedupedExceptions.prefix(exceptionBudget))
        }

        let blockAndCosmeticBudget = max(0, budgetForMain - dedupedExceptions.count)
        if dedupedBlock.count > blockAndCosmeticBudget {
            truncated += (dedupedBlock.count - blockAndCosmeticBudget) + dedupedCosmetic.count
            dedupedBlock = Array(dedupedBlock.prefix(blockAndCosmeticBudget))
            dedupedCosmetic = []
        } else {
            let remainingForCosmetic = blockAndCosmeticBudget - dedupedBlock.count
            if dedupedCosmetic.count > remainingForCosmetic {
                truncated += dedupedCosmetic.count - remainingForCosmetic
                dedupedCosmetic = Array(dedupedCosmetic.prefix(remainingForCosmetic))
            }
        }

        combined.append(contentsOf: dedupedBlock)
        combined.append(contentsOf: dedupedCosmetic)
        combined.append(contentsOf: dedupedExceptions)
        combined.append(contentsOf: tailAllowlistRules)

        if combined.isEmpty {
            combined = [fallbackNoopRule]
        }

        return makeResult(
            rules: combined,
            totalInput: ruleLines.count,
            truncated: truncated,
            skipped: skipped
        )
    }

    /// Validates a compiled Safari Content Blocker JSON payload against Apple's WebKit constraints.
    /// Returns an empty array if valid, or a list of error descriptions.
    public static func validateBlockerJson(_ data: Data) -> [String] {
        var errors: [String] = []
        let rules: [SafariBlockerRule]
        do {
            rules = try JSONDecoder().decode([SafariBlockerRule].self, from: data)
        } catch {
            return ["Invalid JSON structure: \(error.localizedDescription)"]
        }

        if rules.isEmpty {
            errors.append("Rule list must not be empty")
        }
        if rules.count > defaultMaxRules {
            errors.append("Rule count \(rules.count) exceeds Safari limit \(defaultMaxRules)")
        }

        let allowedActions: Set<String> = [
            "block", "block-cookies", "css-display-none", "ignore-previous-rules", "make-https",
        ]
        let allowedResourceTypes: Set<String> = [
            "document", "image", "style-sheet", "script", "font", "raw", "svg-document", "media", "popup",
        ]
        let allowedLoadTypes: Set<String> = ["first-party", "third-party"]

        for (index, rule) in rules.enumerated() {
            let filter = rule.trigger.urlFilter
            if filter.isEmpty {
                errors.append("Rule[\(index)] has empty url-filter")
            }
            if !isPureAsciiPrintable(filter) {
                errors.append("Rule[\(index)] url-filter contains non-ASCII characters")
            }
            if containsUnsupportedWebKitRegex(filter) {
                errors.append("Rule[\(index)] url-filter uses unsupported WebKit regex construct: \(filter)")
            }
            if rule.trigger.ifDomain != nil && rule.trigger.unlessDomain != nil {
                errors.append("Rule[\(index)] sets both if-domain and unless-domain")
            }
            if let ifD = rule.trigger.ifDomain {
                if ifD.isEmpty {
                    errors.append("Rule[\(index)] has empty if-domain array")
                }
                for d in ifD where !isPureAsciiPrintable(d) || d != d.lowercased() {
                    errors.append("Rule[\(index)] invalid if-domain entry: \(d)")
                }
            }
            if let unD = rule.trigger.unlessDomain {
                if unD.isEmpty {
                    errors.append("Rule[\(index)] has empty unless-domain array")
                }
                for d in unD where !isPureAsciiPrintable(d) || d != d.lowercased() {
                    errors.append("Rule[\(index)] invalid unless-domain entry: \(d)")
                }
            }
            if let resTypes = rule.trigger.resourceType {
                for r in resTypes where !allowedResourceTypes.contains(r) {
                    errors.append("Rule[\(index)] invalid resource-type: \(r)")
                }
            }
            if let loadTypes = rule.trigger.loadType {
                for l in loadTypes where !allowedLoadTypes.contains(l) {
                    errors.append("Rule[\(index)] invalid load-type: \(l)")
                }
            }
            if !allowedActions.contains(rule.action.type) {
                errors.append("Rule[\(index)] invalid action type: \(rule.action.type)")
            }
            if rule.action.type == "css-display-none" {
                if (rule.action.selector ?? "").trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                    errors.append("Rule[\(index)] css-display-none missing selector")
                }
            }
        }
        return errors
    }

    // MARK: - Conversion Internals

    private static func convertNetworkRule(_ line: String) -> SafariBlockerRule? {
        // Skip raw regex network rules `/.../` (often contain unsupported WebKit regex syntax)
        let isException: Bool
        var rest: String
        if line.hasPrefix("@@") {
            isException = true
            rest = String(line.dropFirst(2))
        } else {
            isException = false
            rest = line
        }

        if rest.hasPrefix("/") && rest.hasSuffix("/") && rest.count >= 3 {
            return nil
        }

        var patternPart = rest
        var modifiersPart: String? = nil
        if let dollarIdx = rest.lastIndex(of: "$") {
            patternPart = String(rest[..<dollarIdx])
            modifiersPart = String(rest[rest.index(after: dollarIdx)...])
        }

        // Parse modifiers
        var resourceTypes: [String] = []
        var loadType: [String]? = nil
        var ifDomains: [String] = []
        var unlessDomains: [String] = []
        var caseSensitive: Bool? = nil

        if let modStr = modifiersPart, !modStr.isEmpty {
            let options = modStr.split(separator: ",").map { $0.trimmingCharacters(in: .whitespaces) }
            for opt in options {
                let lower = opt.lowercased()
                if lower == "third-party" || lower == "3p" {
                    loadType = ["third-party"]
                } else if lower == "~third-party" || lower == "first-party" || lower == "1p" {
                    loadType = ["first-party"]
                } else if lower == "important" {
                    continue
                } else if lower == "match-case" {
                    caseSensitive = true
                } else if lower == "script" {
                    resourceTypes.append("script")
                } else if lower == "image" {
                    resourceTypes.append("image")
                } else if lower == "stylesheet" {
                    resourceTypes.append("style-sheet")
                } else if lower == "font" {
                    resourceTypes.append("font")
                } else if lower == "xmlhttprequest" || lower == "xhr" || lower == "fetch" || lower == "ping" || lower == "websocket" {
                    resourceTypes.append("raw")
                } else if lower == "media" {
                    resourceTypes.append("media")
                } else if lower == "popup" {
                    resourceTypes.append("popup")
                } else if lower == "document" || lower == "subdocument" {
                    resourceTypes.append("document")
                } else if lower.hasPrefix("domain=") {
                    let rawList = String(opt.dropFirst("domain=".count))
                    for item in rawList.split(separator: "|") {
                        let token = String(item).trimmingCharacters(in: .whitespaces).lowercased()
                        if token.hasPrefix("~") {
                            if let d = DnsFilterEngine.normalizeDomain(String(token.dropFirst())) {
                                unlessDomains.append(d)
                            }
                        } else if let d = DnsFilterEngine.normalizeDomain(token) {
                            ifDomains.append(d)
                        }
                    }
                } else if lower == "badfilter" || lower.hasPrefix("redirect") || lower.hasPrefix("removeparam")
                    || lower.hasPrefix("csp") || lower.hasPrefix("replace") || lower.hasPrefix("rewrite")
                    || lower.hasPrefix("header") || lower.hasPrefix("cookie") || lower.hasPrefix("app=")
                {
                    // Unsupported modifier in Safari Content Blocker — skip safely
                    return nil
                } else if lower.hasPrefix("~") {
                    // Negated resource type isn't directly representable safely without dropping specificity
                    return nil
                }
            }
        }

        guard let urlFilter = buildSafariUrlFilter(from: patternPart) else {
            return nil
        }

        guard isPureAsciiPrintable(urlFilter), !containsUnsupportedWebKitRegex(urlFilter) else {
            return nil
        }

        // Enforce Safari mutual exclusion: never set both if-domain and unless-domain
        let finalIfDomain: [String]?
        let finalUnlessDomain: [String]?
        if !ifDomains.isEmpty {
            finalIfDomain = Array(Set(ifDomains)).sorted().map { "*\($0)" }
            finalUnlessDomain = nil
        } else if !unlessDomains.isEmpty {
            finalIfDomain = nil
            finalUnlessDomain = Array(Set(unlessDomains)).sorted().map { "*\($0)" }
        } else {
            finalIfDomain = nil
            finalUnlessDomain = nil
        }

        let uniqueResTypes = resourceTypes.isEmpty ? nil : Array(Set(resourceTypes)).sorted()

        let trigger = SafariBlockerTrigger(
            urlFilter: urlFilter,
            urlFilterIsCaseSensitive: caseSensitive,
            ifDomain: finalIfDomain,
            unlessDomain: finalUnlessDomain,
            resourceType: uniqueResTypes,
            loadType: loadType
        )
        let action = SafariBlockerAction(type: isException ? "ignore-previous-rules" : "block")
        return SafariBlockerRule(trigger: trigger, action: action)
    }

    private static func buildSafariUrlFilter(from rawPattern: String) -> String? {
        let pattern = rawPattern.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !pattern.isEmpty, isPureAsciiPrintable(pattern) else { return nil }

        // Domain anchor: `||domain^` or `||domain/path*`
        if pattern.hasPrefix("||") {
            let body = String(pattern.dropFirst(2))
            guard !body.isEmpty else { return nil }

            // Pure domain rule `||example.com^` or `||example.com`
            var domainCandidate = body
            let hadCaret = domainCandidate.hasSuffix("^")
            if hadCaret { domainCandidate.removeLast() }
            if !domainCandidate.contains("/") && !domainCandidate.contains("*") && !domainCandidate.contains("?") {
                guard let normalized = DnsFilterEngine.normalizeDomain(domainCandidate) else {
                    return nil
                }
                let escapedDomain = escapeWebKitLiteral(normalized)
                return "^https?://+([^:/]+\\.)?\(escapedDomain)[:/]"
            }

            // Domain + path rule: e.g. `||connect.facebook.net/signals/*`
            if let slashIdx = body.firstIndex(of: "/") {
                let hostPart = String(body[..<slashIdx])
                let pathPart = String(body[slashIdx...])
                guard let normalizedHost = DnsFilterEngine.normalizeDomain(hostPart) else {
                    return nil
                }
                let escapedHost = escapeWebKitLiteral(normalizedHost)
                let escapedPath = convertWildcardPattern(pathPart)
                return "^https?://+([^:/]+\\.)?\(escapedHost)\(escapedPath)"
            }
            return nil
        }

        // Start-anchored URL: `|https://...`
        if pattern.hasPrefix("|") {
            let body = String(pattern.dropFirst())
            guard !body.isEmpty else { return nil }
            let converted = convertWildcardPattern(body)
            return "^\(converted)"
        }

        // Generic URL substring pattern: e.g. `/ads/banner^`, `/pagead/`, `&ad_type=`
        guard pattern.count >= 4 else { return nil }
        let converted = convertWildcardPattern(pattern)
        guard !converted.isEmpty else { return nil }
        return converted
    }

    private static func escapeWebKitLiteral(_ text: String) -> String {
        let special: Set<Character> = [".", "+", "?", "^", "$", "(", ")", "[", "]", "{", "}", "\\", "|", "*"]
        var out = ""
        out.reserveCapacity(text.count + 8)
        for ch in text {
            if special.contains(ch) {
                out.append("\\")
            }
            out.append(ch)
        }
        return out
    }

    private static func convertWildcardPattern(_ text: String) -> String {
        let special: Set<Character> = [".", "+", "?", "$", "(", ")", "[", "]", "{", "}", "\\", "|"]
        var out = ""
        out.reserveCapacity(text.count + 16)
        for ch in text {
            if ch == "*" {
                out.append(".*")
            } else if ch == "^" {
                out.append("[^a-zA-Z0-9_.%-]")
            } else if special.contains(ch) {
                out.append("\\")
                out.append(ch)
            } else {
                out.append(ch)
            }
        }
        return out
    }

    private static func parseCosmeticDomains(_ raw: String) -> (positive: [String], negative: [String]) {
        guard !raw.isEmpty else { return ([], []) }
        var pos: [String] = []
        var neg: [String] = []
        for item in raw.split(separator: ",") {
            let token = String(item).trimmingCharacters(in: .whitespaces).lowercased()
            if token.hasPrefix("~") {
                if let d = DnsFilterEngine.normalizeDomain(String(token.dropFirst())) {
                    neg.append(d)
                }
            } else if let d = DnsFilterEngine.normalizeDomain(token) {
                pos.append(d)
            }
        }
        return (Array(Set(pos)).sorted(), Array(Set(neg)).sorted())
    }

    private static func isSafeCssSelector(_ selector: String) -> Bool {
        guard !selector.isEmpty, selector.count <= 512 else { return false }
        let unsupportedTokens = [
            ":has-text(",
            ":-abp-",
            ":xpath(",
            ":upward(",
            ":matches-css(",
            ":matches-attr(",
            ":matches-property(",
            ":style(",
            ":remove(",
            ":watch-attr(",
            ":others(",
            "[-ext-",
        ]
        let lower = selector.lowercased()
        for token in unsupportedTokens where lower.contains(token) {
            return false
        }
        return true
    }

    private static func normalizeDomainList(_ domains: [String]) -> [String] {
        var seen = Set<String>()
        var result: [String] = []
        for raw in domains {
            if let d = DnsFilterEngine.normalizeDomain(raw), seen.insert(d).inserted {
                result.append(d)
            }
        }
        return result.sorted()
    }

    private static func deduplicate(_ rules: [SafariBlockerRule]) -> [SafariBlockerRule] {
        var seen = Set<String>()
        var result: [SafariBlockerRule] = []
        result.reserveCapacity(rules.count)
        for rule in rules {
            let key = "\(rule.action.type)|\(rule.action.selector ?? "")|\(rule.trigger.urlFilter)|\(rule.trigger.ifDomain?.joined(separator: ",") ?? "")|\(rule.trigger.unlessDomain?.joined(separator: ",") ?? "")|\(rule.trigger.loadType?.joined(separator: ",") ?? "")|\(rule.trigger.resourceType?.joined(separator: ",") ?? "")"
            if seen.insert(key).inserted {
                result.append(rule)
            }
        }
        return result
    }

    private static func isPureAsciiPrintable(_ s: String) -> Bool {
        for scalar in s.unicodeScalars {
            if scalar.value < 0x20 || scalar.value > 0x7E {
                return false
            }
        }
        return true
    }

    /// Detects regex constructs rejected by Apple WebKit's Content Blocker URLFilterParser:
    /// unescaped `|`, unescaped `{`, `(?:`, `(?=`, `(?!`, `(?<`, `\d`, `\w`, `\s`.
    private static func containsUnsupportedWebKitRegex(_ pattern: String) -> Bool {
        let chars = Array(pattern)
        var i = 0
        var inCharClass = false
        while i < chars.count {
            let c = chars[i]
            if c == "\\" {
                if i + 1 < chars.count {
                    let next = chars[i + 1]
                    if !inCharClass && (next == "d" || next == "D" || next == "w" || next == "W" || next == "s" || next == "S") {
                        return true
                    }
                    i += 2
                    continue
                }
                i += 1
                continue
            }
            if c == "[" {
                inCharClass = true
            } else if c == "]" {
                inCharClass = false
            } else if !inCharClass {
                if c == "|" || c == "{" || c == "}" {
                    return true
                }
                if c == "(" && i + 1 < chars.count && chars[i + 1] == "?" {
                    return true
                }
            }
            i += 1
        }
        return false
    }

    private static func makeResult(
        rules: [SafariBlockerRule],
        totalInput: Int,
        truncated: Int,
        skipped: Int
    ) -> ContentBlockerCompilationResult {
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.withoutEscapingSlashes]
        let data = (try? encoder.encode(rules)) ?? fallbackNoopJsonData()
        return ContentBlockerCompilationResult(
            rules: rules,
            jsonData: data,
            totalInputLines: totalInput,
            truncatedCount: truncated,
            skippedCount: skipped
        )
    }
}

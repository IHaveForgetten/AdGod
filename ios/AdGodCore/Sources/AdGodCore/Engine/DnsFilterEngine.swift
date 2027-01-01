import Foundation

public struct DnsEvaluationResult: Equatable, Sendable {
    public let action: FilteringAction
    public let matchedRule: String?
    public let isImportant: Bool

    public var isBlocked: Bool {
        action.isBlocked
    }

    public init(action: FilteringAction, matchedRule: String? = nil, isImportant: Bool = false) {
        self.action = action
        self.matchedRule = matchedRule
        self.isImportant = isImportant
    }
}

/// High-performance DNS domain filter engine with strict anti-overblocking guards.
/// Supports `||domain^`, `@@||domain^`, hosts format, `/regex/`, plain threat lists, and `$important`.
/// Safely skips HTTP path rules, cosmetic rules, and HTTP-only modifiers (`$third-party`, `$script`, `$domain=`, etc.).
public final class DnsFilterEngine: @unchecked Sendable {
    private struct CompiledRegex {
        let pattern: String
        let regex: NSRegularExpression
        let rawRule: String
    }

    private var importantAllowDomains: [String: String] = [:]
    private var importantBlockDomains: [String: String] = [:]
    private var normalAllowDomains: [String: String] = [:]
    private var normalBlockDomains: [String: String] = [:]
    private var threatBlockDomains: [String: String] = [:]

    private var importantAllowRegexes: [CompiledRegex] = []
    private var importantBlockRegexes: [CompiledRegex] = []
    private var normalAllowRegexes: [CompiledRegex] = []
    private var normalBlockRegexes: [CompiledRegex] = []

    public private(set) var totalRulesLoaded: Int = 0
    private var enabled: Bool = true
    private var browsingSecurityEnabled: Bool = true

    private static let ignoredHosts: Set<String> = [
        "localhost",
        "localhost.localdomain",
        "local",
        "broadcasthost",
        "ip6-localhost",
        "ip6-loopback",
        "ip6-localnet",
        "ip6-mcastprefix",
        "ip6-allnodes",
        "ip6-allrouters",
        "ip6-allhosts",
        "0.0.0.0",
        "127.0.0.1",
        "::1",
        "::",
    ]

    public init() {}

    public func configure(
        settings: AppSettings,
        cachedFilterResolver: (String) -> String? = { _ in nil }
    ) {
        reset()
        self.enabled = settings.general.protectionEnabled && settings.dns.enabled
        self.browsingSecurityEnabled = settings.general.browsingSecurityEnabled

        guard self.enabled else { return }

        // Load enabled DNS filter lists
        for filter in settings.dns.dnsFilters where filter.enabled {
            let isThreatList = filter.url.lowercased().contains("starter_threats") || filter.id == "builtin-threats"
            if isThreatList && !browsingSecurityEnabled {
                continue
            }
            let content: String?
            if filter.url.lowercased().hasPrefix("builtin://") {
                content = BuiltinAssets.loadBuiltinURL(filter.url)
            } else {
                content = cachedFilterResolver(filter.id)
            }
            if let text = content, !text.isEmpty {
                addRules(from: text, isThreatList: isThreatList)
            }
        }

        // Load user DNS rules
        for rule in settings.dns.dnsUserRules {
            addRuleLine(rule, isThreatList: false)
        }

        // Respect site allowlist when not inverted
        if !settings.adBlocker.allowlistInverted {
            for domain in settings.adBlocker.allowlist {
                if let normalized = Self.normalizeDomain(domain) {
                    normalAllowDomains[normalized] = "@@||\(normalized)^"
                }
            }
        }
    }

    public func reset() {
        importantAllowDomains.removeAll()
        importantBlockDomains.removeAll()
        normalAllowDomains.removeAll()
        normalBlockDomains.removeAll()
        threatBlockDomains.removeAll()
        importantAllowRegexes.removeAll()
        importantBlockRegexes.removeAll()
        normalAllowRegexes.removeAll()
        normalBlockRegexes.removeAll()
        totalRulesLoaded = 0
        enabled = true
        browsingSecurityEnabled = true
    }

    public func addRules(from text: String, isThreatList: Bool = false) {
        text.enumerateLines { line, _ in
            self.addRuleLine(line, isThreatList: isThreatList)
        }
    }

    public func addRuleLine(_ rawLine: String, isThreatList: Bool = false) {
        let line = rawLine.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !line.isEmpty else { return }

        // Skip comments and metadata headers
        if line.hasPrefix("!") || line.hasPrefix("[") {
            return
        }
        if line.hasPrefix("#") {
            return
        }

        // Skip cosmetic, scriptlet, and HTML filtering rules
        if line.contains("##") || line.contains("#@#") || line.contains("#?#")
            || line.contains("#%#") || line.contains("$$") || line.contains("$@$")
        {
            return
        }

        // Try hosts-file format first: `0.0.0.0 domain.com` or `127.0.0.1 domain.com`
        if parseHostsLine(line, isThreatList: isThreatList) {
            return
        }

        // Strip trailing inline comment starting with whitespace + `#`
        let workingLine: String
        if let commentRange = line.range(of: " #") {
            workingLine = String(line[..<commentRange.lowerBound]).trimmingCharacters(in: .whitespaces)
        } else {
            workingLine = line
        }

        // Detect exception prefix `@@`
        let isException: Bool
        let afterException: String
        if workingLine.hasPrefix("@@") {
            isException = true
            afterException = String(workingLine.dropFirst(2))
        } else {
            isException = false
            afterException = workingLine
        }

        // Split rule body and modifiers `$...` (be careful with regexes ending in `$/` vs `/regex/$important`)
        let body: String
        let modifierString: String?
        if afterException.hasPrefix("/") {
            // Regex rule: find closing `/` after index 0
            let rest = afterException.dropFirst()
            guard let closingSlash = rest.lastIndex(of: "/") else { return }
            body = String(afterException[...closingSlash])
            let afterSlash = afterException[afterException.index(after: closingSlash)...]
            if afterSlash.isEmpty {
                modifierString = nil
            } else if afterSlash.hasPrefix("$") {
                modifierString = String(afterSlash.dropFirst())
            } else {
                // Invalid trailing chars after regex
                return
            }
        } else if let dollarIdx = afterException.lastIndex(of: "$") {
            body = String(afterException[..<dollarIdx])
            modifierString = String(afterException[afterException.index(after: dollarIdx)...])
        } else {
            body = afterException
            modifierString = nil
        }

        // Strict modifier check (anti-overblocking):
        // Only allow no modifiers or `$important`. Skip any HTTP-only or unsupported modifier
        // (`$third-party`, `$script`, `$image`, `$domain=`, `$badfilter`, `$redirect=`, `$dnstype=`, etc.).
        var isImportant = false
        if let modStr = modifierString {
            let parts = modStr.split(separator: ",").map { $0.trimmingCharacters(in: .whitespaces).lowercased() }
            if parts.isEmpty { return }
            for part in parts {
                if part == "important" {
                    isImportant = true
                } else {
                    return
                }
            }
        }

        // Case 1: Regex rule `/pattern/`
        if body.hasPrefix("/") && body.hasSuffix("/") && body.count >= 3 {
            let pattern = String(body.dropFirst().dropLast())
            guard pattern.count <= 256,
                  let regex = try? NSRegularExpression(pattern: pattern, options: [.caseInsensitive])
            else {
                return
            }
            let compiled = CompiledRegex(pattern: pattern, regex: regex, rawRule: line)
            if isException {
                if isImportant {
                    importantAllowRegexes.append(compiled)
                } else {
                    normalAllowRegexes.append(compiled)
                }
            } else {
                if isImportant {
                    importantBlockRegexes.append(compiled)
                } else {
                    normalBlockRegexes.append(compiled)
                }
            }
            totalRulesLoaded += 1
            return
        }

        // Case 2: Domain anchor rule `||domain^` (or `||domain`)
        if body.hasPrefix("||") {
            var candidate = String(body.dropFirst(2))
            if candidate.hasSuffix("^") {
                candidate.removeLast()
            }
            // Reject URL path rules (`||example.com/ads/*`), query rules, wildcards, ports
            if candidate.contains("/") || candidate.contains("*") || candidate.contains("?")
                || candidate.contains(":") || candidate.contains("^")
            {
                return
            }
            guard let domain = Self.normalizeDomain(candidate) else { return }
            storeDomainRule(
                domain: domain,
                rawRule: line,
                isException: isException,
                isImportant: isImportant,
                isThreatList: isThreatList
            )
            return
        }

        // Case 3: Plain domain (e.g. threat lists `coinhive.com` or `|domain^`)
        if !body.contains("/") && !body.contains("*") && !body.contains("?") && !body.contains(" ") {
            var candidate = body
            if candidate.hasPrefix("|") { candidate.removeFirst() }
            if candidate.hasSuffix("^") { candidate.removeLast() }
            guard let domain = Self.normalizeDomain(candidate) else { return }
            storeDomainRule(
                domain: domain,
                rawRule: line,
                isException: isException,
                isImportant: isImportant,
                isThreatList: isThreatList
            )
        }
    }

    public func evaluate(domain rawDomain: String) -> DnsEvaluationResult {
        guard enabled else {
            return DnsEvaluationResult(action: .allowed)
        }
        guard let domain = Self.normalizeDomain(rawDomain) else {
            return DnsEvaluationResult(action: .allowed)
        }

        // 1. Important allow rules win above everything
        if let rule = matchDomainHierarchy(domain, in: importantAllowDomains)
            ?? matchRegex(domain, in: importantAllowRegexes)
        {
            return DnsEvaluationResult(action: .allowed, matchedRule: rule, isImportant: true)
        }

        // 2. Important block rules override normal allow rules
        if let rule = matchDomainHierarchy(domain, in: importantBlockDomains)
            ?? matchRegex(domain, in: importantBlockRegexes)
        {
            return DnsEvaluationResult(
                action: classifyBlockedAction(domain: domain, isThreat: false),
                matchedRule: rule,
                isImportant: true
            )
        }

        // 3. Normal allow rules override normal block / threat rules
        if let rule = matchDomainHierarchy(domain, in: normalAllowDomains)
            ?? matchRegex(domain, in: normalAllowRegexes)
        {
            return DnsEvaluationResult(action: .allowed, matchedRule: rule, isImportant: false)
        }

        // 4. Threat block list
        if browsingSecurityEnabled,
           let rule = matchDomainHierarchy(domain, in: threatBlockDomains)
        {
            return DnsEvaluationResult(action: .blockedThreat, matchedRule: rule, isImportant: false)
        }

        // 5. Normal DNS block rules
        if let rule = matchDomainHierarchy(domain, in: normalBlockDomains)
            ?? matchRegex(domain, in: normalBlockRegexes)
        {
            return DnsEvaluationResult(
                action: classifyBlockedAction(domain: domain, isThreat: false),
                matchedRule: rule,
                isImportant: false
            )
        }

        return DnsEvaluationResult(action: .allowed)
    }

    // MARK: - Internal Helpers

    private func parseHostsLine(_ line: String, isThreatList: Bool) -> Bool {
        let prefixes = ["0.0.0.0 ", "0.0.0.0\t", "127.0.0.1 ", "127.0.0.1\t", ":: ", "::\t", "::1 ", "::1\t"]
        guard prefixes.contains(where: { line.hasPrefix($0) }) else {
            return false
        }
        let withoutComment: String
        if let hashIdx = line.firstIndex(of: "#") {
            withoutComment = String(line[..<hashIdx])
        } else {
            withoutComment = line
        }
        let tokens = withoutComment.split(whereSeparator: { $0 == " " || $0 == "\t" })
        guard tokens.count >= 2 else { return true }
        for token in tokens.dropFirst() {
            let host = String(token).lowercased()
            if Self.ignoredHosts.contains(host) { continue }
            if let domain = Self.normalizeDomain(host) {
                storeDomainRule(
                    domain: domain,
                    rawRule: line,
                    isException: false,
                    isImportant: false,
                    isThreatList: isThreatList
                )
            }
        }
        return true
    }

    private func storeDomainRule(
        domain: String,
        rawRule: String,
        isException: Bool,
        isImportant: Bool,
        isThreatList: Bool
    ) {
        if isException {
            if isImportant {
                importantAllowDomains[domain] = rawRule
            } else {
                normalAllowDomains[domain] = rawRule
            }
        } else if isImportant {
            importantBlockDomains[domain] = rawRule
        } else if isThreatList {
            threatBlockDomains[domain] = rawRule
        } else {
            normalBlockDomains[domain] = rawRule
        }
        totalRulesLoaded += 1
    }

    private func matchDomainHierarchy(_ domain: String, in table: [String: String]) -> String? {
        if table.isEmpty { return nil }
        if let exact = table[domain] {
            return exact
        }
        var current = Substring(domain)
        while let dotIdx = current.firstIndex(of: ".") {
            let nextStart = current.index(after: dotIdx)
            guard nextStart < current.endIndex else { break }
            current = current[nextStart...]
            if let match = table[String(current)] {
                return match
            }
        }
        return nil
    }

    private func matchRegex(_ domain: String, in list: [CompiledRegex]) -> String? {
        guard !list.isEmpty else { return nil }
        let range = NSRange(domain.startIndex..<domain.endIndex, in: domain)
        for item in list {
            if item.regex.firstMatch(in: domain, options: [], range: range) != nil {
                return item.rawRule
            }
        }
        return nil
    }

    private func classifyBlockedAction(domain: String, isThreat: Bool) -> FilteringAction {
        if isThreat { return .blockedThreat }
        let info = CompanyDb.lookup(domain: domain)
        switch info.category {
        case "Analytics", "Telemetry":
            return .blockedTracker
        case "Advertising":
            return .blockedAd
        default:
            return .blockedDns
        }
    }

    public static func normalizeDomain(_ raw: String) -> String? {
        var s = raw.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        while s.hasSuffix(".") {
            s.removeLast()
        }
        guard !s.isEmpty, s.count <= 253, s.contains(".") else {
            return nil
        }
        if s.hasPrefix(".") || s.contains("..") {
            return nil
        }
        for scalar in s.unicodeScalars {
            let v = scalar.value
            let isLower = v >= 97 && v <= 122
            let isDigit = v >= 48 && v <= 57
            let isAllowedPunct = v == 45 || v == 46 || v == 95 // - . _
            if !(isLower || isDigit || isAllowedPunct) {
                return nil
            }
        }
        return s
    }
}

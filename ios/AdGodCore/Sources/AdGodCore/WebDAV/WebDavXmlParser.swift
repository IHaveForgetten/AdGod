import Foundation

/// Namespace-agnostic, case-insensitive WebDAV PROPFIND XML parser.
/// Strictly ignores 404/non-2xx propstat blocks, collections, directory self-hrefs,
/// path-traversal filenames, and non-backup files (such as `adgod-sync-state*.json`).
public enum WebDavXmlParser {
    public static func parseBackupEntries(
        xmlData: Data,
        remoteDir: String
    ) throws -> [WebDavBackupEntry] {
        let normalizedDir = try WebDavPaths.normalizeRemoteDir(remoteDir)
        let delegate = PropfindParserDelegate()
        let parser = XMLParser(data: xmlData)
        parser.delegate = delegate
        parser.shouldProcessNamespaces = false
        parser.shouldReportNamespacePrefixes = false

        guard parser.parse() else {
            let msg = parser.parserError?.localizedDescription ?? "Unknown XML error"
            throw WebDavError.xmlParseError(msg)
        }

        let dirPathNoSlash = normalizedDir == "/" ? "" : normalizedDir
        var entries: [WebDavBackupEntry] = []
        var seenFileNames = Set<String>()

        for item in delegate.responses {
            guard !item.isCollection else { continue }
            guard let rawHref = item.href?.trimmingCharacters(in: .whitespacesAndNewlines),
                  !rawHref.isEmpty
            else {
                continue
            }

            // Skip collection/directory self hrefs
            if rawHref.hasSuffix("/") {
                continue
            }

            // Extract percent-encoded path portion whether href is absolute URL or relative path
            // (preserving %2F so encoded path separators cannot slip past traversal checks).
            let hrefPath: String
            if rawHref.contains("://"), let comps = URLComponents(string: rawHref) {
                hrefPath = comps.percentEncodedPath
            } else if let qIdx = rawHref.firstIndex(of: "?") {
                hrefPath = String(rawHref[..<qIdx])
            } else {
                hrefPath = rawHref
            }

            var trimmedPath = hrefPath
            while trimmedPath.hasSuffix("/") && trimmedPath.count > 1 {
                trimmedPath.removeLast()
            }
            if !dirPathNoSlash.isEmpty && trimmedPath.lowercased().hasSuffix(dirPathNoSlash.lowercased()) {
                // Directory self-entry without trailing slash
                if trimmedPath == dirPathNoSlash || trimmedPath.hasSuffix("/" + dirPathNoSlash.dropFirst()) {
                    continue
                }
            }

            // Extract final raw segment BEFORE percent-decoding so `%2F` cannot sneak in as a path separator
            let rawSegment = trimmedPath.split(separator: "/").last.map(String.init) ?? trimmedPath
            guard let decodedName = rawSegment.removingPercentEncoding else {
                continue
            }

            // Path traversal guard + strict backup filename regex check
            guard WebDavPaths.isSafePureFileName(decodedName),
                  let parsed = WebDavPaths.parseBackupFileName(decodedName)
            else {
                continue
            }

            guard seenFileNames.insert(decodedName).inserted else { continue }

            entries.append(WebDavBackupEntry(
                fileName: decodedName,
                sourceApp: parsed.sourceApp,
                encrypted: parsed.encrypted,
                sizeBytes: max(0, item.contentLength),
                lastModified: item.lastModified
            ))
        }

        // Sort newest first (descending by UTC timestamp filename)
        entries.sort { $0.fileName > $1.fileName }
        return entries
    }

    private struct ParsedResponse {
        var href: String?
        var isCollection: Bool = false
        var contentLength: Int64 = 0
        var lastModified: String?
    }

    private struct PropstatAccumulator {
        var statusText: String = ""
        var isCollection: Bool = false
        var contentLength: Int64?
        var lastModified: String?
    }

    private final class PropfindParserDelegate: NSObject, XMLParserDelegate {
        var responses: [ParsedResponse] = []

        private var inResponse = false
        private var inPropstat = false
        private var inResourceType = false
        private var currentResponse: ParsedResponse?
        private var currentPropstat: PropstatAccumulator?
        private var currentElementLocalName = ""
        private var textBuffer = ""

        private static func localName(of elementName: String) -> String {
            if let colonIdx = elementName.lastIndex(of: ":") {
                return String(elementName[elementName.index(after: colonIdx)...]).lowercased()
            }
            return elementName.lowercased()
        }

        func parser(
            _ parser: XMLParser,
            didStartElement elementName: String,
            namespaceURI: String?,
            qualifiedName qName: String?,
            attributes attributeDict: [String: String] = [:]
        ) {
            let local = Self.localName(of: elementName)
            currentElementLocalName = local
            textBuffer = ""

            switch local {
            case "response":
                inResponse = true
                currentResponse = ParsedResponse()
            case "propstat":
                if inResponse {
                    inPropstat = true
                    currentPropstat = PropstatAccumulator()
                }
            case "resourcetype":
                if inPropstat {
                    inResourceType = true
                }
            case "collection":
                if inResourceType {
                    currentPropstat?.isCollection = true
                }
            default:
                break
            }
        }

        func parser(_ parser: XMLParser, foundCharacters string: String) {
            textBuffer.append(string)
        }

        func parser(
            _ parser: XMLParser,
            didEndElement elementName: String,
            namespaceURI: String?,
            qualifiedName qName: String?
        ) {
            let local = Self.localName(of: elementName)
            let trimmed = textBuffer.trimmingCharacters(in: .whitespacesAndNewlines)

            switch local {
            case "href":
                if inResponse && !inPropstat && !trimmed.isEmpty {
                    currentResponse?.href = trimmed
                }
            case "status":
                if inPropstat {
                    currentPropstat?.statusText = trimmed
                }
            case "getcontentlength":
                if inPropstat, let bytes = Int64(trimmed) {
                    currentPropstat?.contentLength = bytes
                }
            case "getlastmodified":
                if inPropstat && !trimmed.isEmpty {
                    currentPropstat?.lastModified = trimmed
                }
            case "resourcetype":
                inResourceType = false
            case "propstat":
                if let ps = currentPropstat, Self.isSuccessStatus(ps.statusText) {
                    if ps.isCollection {
                        currentResponse?.isCollection = true
                    }
                    if let len = ps.contentLength {
                        currentResponse?.contentLength = len
                    }
                    if let mod = ps.lastModified {
                        currentResponse?.lastModified = mod
                    }
                }
                currentPropstat = nil
                inPropstat = false
            case "response":
                if let resp = currentResponse {
                    responses.append(resp)
                }
                currentResponse = nil
                inResponse = false
            default:
                break
            }

            textBuffer = ""
            currentElementLocalName = ""
        }

        private static func isSuccessStatus(_ statusLine: String) -> Bool {
            if statusLine.isEmpty {
                // Some minimal WebDAV servers omit <status> inside a single OK propstat
                return true
            }
            // Typical format: "HTTP/1.1 200 OK"
            let parts = statusLine.split(separator: " ")
            if parts.count >= 2, let code = Int(parts[1]) {
                return (200...299).contains(code)
            }
            return statusLine.contains(" 200")
        }
    }
}

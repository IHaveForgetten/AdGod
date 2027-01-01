import AdGodCore
import Foundation
import UniformTypeIdentifiers

final class ContentBlockerRequestHandler: NSObject, NSExtensionRequestHandling {
    func beginRequest(with context: NSExtensionContext) {
        let store = AppGroupStore.shared
        let blockerURL = store.blockerListURL

        // Ensure a valid, Apple WebKit-compliant blockerList.json exists before handing to Safari.
        var hasValidFile = false
        if let existingData = store.loadBlockerListJson(),
           ContentBlockerConverter.validateBlockerJson(existingData).isEmpty
        {
            hasValidFile = true
        }

        if !hasValidFile {
            let settings = store.loadSettings()
            let compiled = ContentBlockerConverter.compile(settings: settings) { filterId in
                store.cachedFilterText(for: filterId)
            }
            let safeData = ContentBlockerConverter.validateBlockerJson(compiled.jsonData).isEmpty
                ? compiled.jsonData
                : ContentBlockerConverter.fallbackNoopJsonData()
            try? store.saveBlockerListJson(safeData)
            hasValidFile = FileManager.default.fileExists(atPath: blockerURL.path)
        }

        let attachment: NSItemProvider
        if hasValidFile, let provider = NSItemProvider(contentsOf: blockerURL) {
            attachment = provider
        } else {
            let fallback = ContentBlockerConverter.fallbackNoopJsonData()
            attachment = NSItemProvider(item: fallback as NSData, typeIdentifier: UTType.json.identifier)
        }

        let item = NSExtensionItem()
        item.attachments = [attachment]
        context.completeRequest(returningItems: [item], completionHandler: nil)
    }
}

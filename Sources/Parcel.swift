import Foundation

/// Files travel as they are. Folders travel as a zip each.
enum Parcel {
    static func isFolder(_ u: URL) -> Bool { (try? u.resourceValues(forKeys: [.isDirectoryKey]))?.isDirectory ?? false }
    static func prepare(_ urls: [URL], _ done: @escaping ([URL]?) -> Void) {
        guard urls.contains(where: isFolder) else { return done(urls) }
        DispatchQueue.global(qos: .userInitiated).async { let r = try? urls.map { isFolder($0) ? try zip($0) : $0 }; DispatchQueue.main.async { done(r) } }
    }
    private static func zip(_ folder: URL) throws -> URL {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent("splat-pack-" + UUID().uuidString)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        let out = dir.appendingPathComponent(folder.lastPathComponent + ".zip"), p = Process()
        p.executableURL = URL(fileURLWithPath: "/usr/bin/ditto"); p.arguments = ["-c", "-k", "--norsrc", "--keepParent", folder.path, out.path]
        try p.run(); p.waitUntilExit(); guard p.terminationStatus == 0 else { throw CocoaError(.fileWriteUnknown) }; return out
    }
}

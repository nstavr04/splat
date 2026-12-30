import CryptoKit
import Foundation
import Network
import Security

/// This Mac's own certificate, made once on first launch, like LocalSend does. Its fingerprint is how friends recognise you.
struct Identity {
    let sec: SecIdentity, print: String

    /// `dir` nil makes a throwaway identity for checks.
    static func load(from dir: URL?) throws -> Identity {
        let file = dir?.appendingPathComponent("identity")
        if let file, let d = try? Data(contentsOf: file), d.count > 97, let i = try? make(key: d.prefix(97), cert: d.dropFirst(97)) { return i }
        let key = P256.Signing.PrivateKey(), cert = try certificate(key), id = try make(key: key.x963Representation, cert: cert)
        if let dir, let file {
            try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700])
            guard FileManager.default.createFile(atPath: file.path, contents: key.x963Representation + cert, attributes: [.posixPermissions: 0o600]) else { throw CocoaError(.fileWriteUnknown) }
        }
        return id
    }
    static func fingerprint(_ der: Data) -> String { SHA256.hash(data: der).map { String(format: "%02x", $0) }.joined() }

    private static func make(key: Data, cert: Data) throws -> Identity {
        let a: [CFString: Any] = [kSecAttrKeyType: kSecAttrKeyTypeECSECPrimeRandom, kSecAttrKeyClass: kSecAttrKeyClassPrivate]
        guard let k = SecKeyCreateWithData(Data(key) as CFData, a as CFDictionary, nil), let c = SecCertificateCreateWithData(nil, Data(cert) as CFData),
              let i = SecIdentityCreate(nil, c, k) else { throw CocoaError(.coderInvalidValue) }
        return Identity(sec: i, print: fingerprint(Data(cert)))
    }
    /// The smallest valid self-signed X.509 certificate.
    private static func certificate(_ key: P256.Signing.PrivateKey) throws -> Data {
        func tlv(_ tag: UInt8, _ parts: Data...) -> Data {
            let c = parts.reduce(Data(), +), n = c.count
            return Data([tag] + (n < 128 ? [UInt8(n)] : n < 256 ? [0x81, UInt8(n)] : [0x82, UInt8(n >> 8), UInt8(n & 255)])) + c
        }
        let algorithm = tlv(0x30, tlv(0x06, Data([0x2A, 0x86, 0x48, 0xCE, 0x3D, 0x04, 0x03, 0x02])))
        let name = tlv(0x30, tlv(0x31, tlv(0x30, tlv(0x06, Data([0x55, 0x04, 0x03])), tlv(0x0C, Data("Splat".utf8)))))
        let dates = tlv(0x30, tlv(0x17, Data("260101000000Z".utf8)), tlv(0x17, Data("491231235959Z".utf8)))
        let serial = tlv(0x02, Data([1] + (0..<8).map { _ in UInt8.random(in: 0...255) }))
        let body = tlv(0x30, tlv(0xA0, tlv(0x02, Data([2]))), serial, algorithm, name, dates, name, key.publicKey.derRepresentation)
        return tlv(0x30, body, algorithm, tlv(0x03, Data([0]), try key.signature(for: body).derRepresentation))
    }
}

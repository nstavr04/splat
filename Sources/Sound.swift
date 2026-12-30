import AppKit

/// Cartoon sounds, all made here from maths, so there are no audio files or licences to track.
enum Sound {
    private static let rate = 44100.0
    private static var playing: [NSSound] = []
    static var muted = false

    /// Samples `f` over time, evens out the loudness and softens both ends so nothing clicks.
    static func make(_ seconds: Double, level: Double = 0.8, _ f: (Double) -> Double) -> Data {
        let n = Int(seconds * rate); var v = (0..<n).map { f(Double($0) / rate) }
        let peak = max(0.001, v.map(abs).max() ?? 1), edge = 180
        for i in 0..<n { v[i] = v[i] / peak * level * min(1, Double(min(i, n - 1 - i)) / Double(i < n / 2 ? 60 : edge * 4)) }
        var d = Data(capacity: 44 + n * 2)
        func u32(_ x: UInt32) { withUnsafeBytes(of: x.littleEndian) { d.append(contentsOf: $0) } }
        func u16(_ x: UInt16) { withUnsafeBytes(of: x.littleEndian) { d.append(contentsOf: $0) } }
        d.append(contentsOf: "RIFF".utf8); u32(UInt32(36 + n * 2)); d.append(contentsOf: "WAVEfmt ".utf8)
        u32(16); u16(1); u16(1); u32(44100); u32(88200); u16(2); u16(16); d.append(contentsOf: "data".utf8); u32(UInt32(n * 2))
        for x in v { u16(UInt16(bitPattern: Int16(max(-1, min(1, x)) * 32000))) }
        return d
    }
    /// A tone whose pitch moves over time without glitching.
    private final class Tone { var p = 0.0; func at(_ hz: Double) -> Double { p += 2 * .pi * hz / rate; return sin(p) } }
    /// One round bubble pop: a short tone that swoops upwards.
    private static func bloop(_ t: Double, _ start: Double, _ hz: Double, _ len: Double) -> Double {
        let u = t - start; guard u > 0, u < len else { return 0 }
        let k = u / len; return sin(2 * .pi * (hz * u + hz * 0.9 * u * k)) * sin(k * .pi) * (1 - 0.4 * k)
    }

    static let gulpData: Data = { let a = Tone(); return make(0.34) { t in
        let k = t / 0.34, hz = t < 0.13 ? 330 - 1500 * t : 135 + 1500 * (t - 0.13); return a.at(hz) * (t < 0.13 ? sin(t / 0.13 * .pi) : sin(min(1, (t - 0.13) / 0.12) * .pi)) * (1 - 0.3 * k) } }()
    /// Balloon-rubber squeaks that climb as you pull.
    static let stretchData: [Data] = (0..<16).map { i in
        let a = Tone(), w = Tone(), f = 210 * pow(2, Double(i) / 7.5)
        return make(0.11, level: 0.34) { t in let k = t / 0.11, x = a.at(f * (1 + 0.16 * k) + 14 * w.at(55)); return (x + 0.35 * x * x * x) * sin(k * .pi) }
    }
    /// Jaw-harp boing: a low twang whose bright spot wobbles up and down.
    static let boingData: Data = { var p = 0.0; return make(1.0) { t in
        p += 2 * .pi * (104 + 34 * exp(-t * 9)) / rate
        let bright = 560 + 430 * sin(2 * .pi * (6.5 * t + 3.5 * t * t)) * exp(-t * 1.2); var y = 0.0
        for k in 1...14 { let g = (Double(k) * 104 - bright) / 210; y += sin(Double(k) * p) * exp(-g * g) }
        return (y + 0.5 * sin(p)) * exp(-t * 3.4) } }()
    static let whistleData: Data = { let a = Tone(), v = Tone(); var air = 0.0; return make(0.60, level: 0.34) { t in
        let k = t / 0.60; air += (Double.random(in: -1...1) - air) * 0.3
        let x = a.at(1650 - 1050 * k * k + 26 * v.at(11)); return (x + 0.12 * air) * (0.3 + 0.7 * sin(k * .pi)) } }() // quiet again by the time it lands

    /// Loud where laptop speakers are loud (500 Hz to 4 kHz): a hard slap, then a wet slurp or a snowy crunch, then drops.
    private static func splatData(poof: Bool, crack: Bool) -> Data {
        let thud = Tone(); var low = 0.0, mid = 0.0, high = 0.0, grain = 0.0
        let drops = (0..<(poof ? 0 : 8)).map { i in (0.13 + Double(i) * 0.07 + .random(in: 0...0.03), Double.random(in: 420...1100), Double.random(in: 0.05...0.09), 0.7 * pow(0.82, Double(i))) }
        return make(poof ? 0.75 : 1.0, level: 0.97) { t in
            let n = Double.random(in: -1...1); low += (n - low) * 0.08; mid += (n - mid) * 0.35; high = mid - low // 0.5 to 3 kHz
            var y = high * 3.4 * exp(-t * 24) + thud.at(240 * exp(-t * 14) + 90) * exp(-t * 14) * 0.8
            if poof {
                if Double.random(in: 0...1) < 0.012 { grain = 1 }; grain *= 0.985 // snow squeaks and crumbles
                y += high * (0.5 + 2.6 * grain) * exp(-t * 5.5) * 1.3
            } else {
                y += high * 2.6 * (0.5 + 0.5 * sin(2 * .pi * (26 * t - 12 * t * t))) * exp(-t * 6)
                y += bloop(t, 0.03, 380, 0.14) * 1.1
            }
            for d in drops { y += bloop(t, d.0, d.1, d.2) * d.3 }
            if crack { for (s, g) in [(0.0, 1.0), (0.018, 0.7), (0.041, 0.5)] where t >= s { y += n * exp(-(t - s) * 260) * g * 1.6 } }
            return tanh(y * 2.4) }
    }
    static let snowData = splatData(poof: true, crack: false), gooData = splatData(poof: false, crack: false), eggData = splatData(poof: false, crack: true)
    static let squeakData: [Data] = (0..<5).map { i in let a = Tone(), up = i % 2 == 0, f = 620.0 + Double(i) * 90
        return make(0.13, level: 0.22) { t in let k = t / 0.13, x = a.at(f * (up ? 1 + 0.45 * k : 1.45 - 0.45 * k)); return (x + 0.25 * x * x * x) * sin(k * .pi) } }
    static let dripData: [Data] = (0..<5).map { i in make(0.16, level: 0.3) { bloop($0, 0, 520 - Double(i) * 70, 0.15) } }
    /// Little toy-piano "there you go".
    static let tadaData: Data = make(0.9, level: 0.5) { t in
        [(0.0, 784.0), (0.09, 988.0), (0.18, 1175.0), (0.30, 1568.0)].reduce(0) { y, n in let u = t - n.0; return u < 0 ? y : y + (sin(2 * .pi * n.1 * u) + 0.28 * sin(2 * .pi * n.1 * 3.01 * u) * exp(-u * 18)) * exp(-u * 6.5) } }
    static let snapData: Data = { let a = Tone(); return make(0.4) { t in Double.random(in: -1...1) * exp(-t * 130) + a.at(900 * exp(-t * 9) + 90) * exp(-t * 9) * 0.8 } }()
    /// Wah, wah, wah, waaah.
    static let failData: Data = { var p = 0.0; let notes: [(Double, Double, Double)] = [(0, 0.24, 233), (0.27, 0.24, 220), (0.54, 0.24, 208), (0.81, 0.75, 196)]
        return make(1.58, level: 0.5) { t in
            guard let n = notes.last(where: { t >= $0.0 }), t - n.0 < n.1 else { return 0 }
            let u = t - n.0, k = u / n.1; p += 2 * .pi * (n.2 * (1 - 0.04 * k) + (n.1 > 0.5 ? 7 * sin(2 * .pi * 6 * u) : 0)) / rate
            let open = 0.35 + 0.65 * sin(k * .pi); var y = 0.0; for h in 1...9 { y += sin(Double(h) * p) / pow(Double(h), 1.9 - 1.2 * open) }
            return y * sin(min(1, k * 6) * .pi / 2) * (1 - k * k) } }()

    private static func play(_ d: Data, _ volume: Float = 1) {
        guard !muted, Prefs.volume > 0.01, let s = NSSound(data: d) else { return }
        playing.removeAll { !$0.isPlaying }; s.volume = volume * Prefs.volume; s.play(); playing.append(s)
    }
    static func warmUp() { DispatchQueue.global(qos: .utility).async { _ = [gulpData, boingData, whistleData, snowData, gooData, eggData, tadaData, snapData, failData]; _ = [stretchData, squeakData, dripData] } }
    static func gulp() { play(gulpData) }
    static func stretch(_ step: Int) { play(stretchData[max(0, min(15, step))]) }
    static func tick() { play(dripData[1]) }
    static func boing() { play(boingData) }
    static func incoming() { play(whistleData) }
    static func splat(_ a: Ammo) { play(a == .snowball ? snowData : a == .egg ? eggData : gooData) }
    static func wipe() { play(squeakData.randomElement()!) }
    static func drip() { play(dripData.randomElement()!) }
    static func tada() { play(tadaData) }
    static func snap() { play(snapData) }
    static func fail() { play(failData) }
}

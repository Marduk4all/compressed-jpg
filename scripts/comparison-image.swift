// Setzt das Vergleichsbild für README und Website zusammen (Englisch und Deutsch):
// Original (Kamera-JPEG) | TIU Compressed JPG | Unterschied ×8 – Ausschnitte 1:1.
// Aufbau wie bei Compressed PDF (scripts/comparison-image.swift).
//
// Vorher:
//   cargo run --release -p tiu-compressed-jpg-engine --example sample_photo -- docs/sample/sample-photo.jpg
//   cargo run --release -p tiu-compressed-jpg-cli -- compress docs/sample/sample-photo.jpg   (→ TIU Compressed JPG/sample-photo_c.jpg, nach docs/sample/ verschieben)
//   cargo run --release -p tiu-compressed-jpg-engine --example sample_photo -- --crops docs/sample/sample-photo.jpg docs/sample/sample-photo_c.jpg docs/images/comparison
// Aufruf (nur macOS): swift scripts/comparison-image.swift [Ordner]   (Default: docs/images)

import AppKit

let root = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent()
let dir = CommandLine.arguments.count > 1 ? URL(fileURLWithPath: CommandLine.arguments[1]) : root.appendingPathComponent("docs/images")
let cmp = dir.appendingPathComponent("comparison")
func size(_ name: String) -> Double {
    let a = try! FileManager.default.attributesOfItem(atPath: root.appendingPathComponent("docs/sample/\(name)").path)
    return (a[.size] as! NSNumber).doubleValue
}
let inBytes = size("sample-photo.jpg"), outBytes = size("sample-photo_c.jpg")

func rgb(_ r: Int, _ g: Int, _ b: Int, _ a: CGFloat = 1) -> NSColor {
    NSColor(srgbRed: CGFloat(r) / 255, green: CGFloat(g) / 255, blue: CGFloat(b) / 255, alpha: a)
}
var german = false
func kb(_ b: Double) -> String {
    let s = b >= 1_048_576 ? String(format: "%.2f MB", b / 1_048_576) : String(format: "%.0f KB", b / 1024)
    return german ? s.replacingOccurrences(of: ".", with: ",") : s
}
let accent = rgb(0xB7, 0x1C, 0x2C), accent2 = rgb(0xE8, 0x5D, 0x3A), muted = rgb(0x6B, 0x5E, 0x60)

let rows = ["barn", "sky"]
let CW = 440, GAP = 32, M = 44
let W = M * 2 + CW * 3 + GAP * 2
let heights = rows.map { NSImage(contentsOf: cmp.appendingPathComponent("\($0)-original.png"))!.representations[0].pixelsHigh }
let HEAD = 210, COLHEAD = 100, ROWGAP = 26, FOOT = 64
let H = HEAD + COLHEAD + heights.reduce(0, +) + ROWGAP * rows.count + FOOT
let saved = Int((1 - outBytes / inBytes) * 100 + 0.5)

for lang in ["en", "de"] {
    let de = lang == "de"
    german = de
    let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: W, pixelsHigh: H, bitsPerSample: 8, samplesPerPixel: 4,
                               hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    NSGraphicsContext.saveGraphicsState()
    let g = NSGraphicsContext(bitmapImageRep: rep)!
    NSGraphicsContext.current = g
    let cg = g.cgContext
    cg.translateBy(x: 0, y: CGFloat(H)); cg.scaleBy(x: 1, y: -1)
    NSGraphicsContext.current = NSGraphicsContext(cgContext: cg, flipped: true)

    func text(_ s: String, _ x: CGFloat, _ y: CGFloat, _ size: CGFloat, _ c: NSColor, bold: Bool = false, width: CGFloat = 2000, align: NSTextAlignment = .left) {
        let p = NSMutableParagraphStyle(); p.alignment = align
        let f = bold ? NSFont.systemFont(ofSize: size, weight: .bold) : NSFont.systemFont(ofSize: size, weight: .regular)
        NSAttributedString(string: s, attributes: [.font: f, .foregroundColor: c, .paragraphStyle: p])
            .draw(with: NSRect(x: x, y: y, width: width, height: 300), options: [.usesLineFragmentOrigin])
    }

    rgb(0xFC, 0xF7, 0xF7).setFill(); NSRect(x: 0, y: 0, width: W, height: H).fill()
    NSGradient(colors: [rgb(0x9E, 0x16, 0x24), accent, accent2])!.draw(in: NSRect(x: 0, y: 0, width: W, height: HEAD), angle: 0)
    text(de ? "Gleiches Bild – \(saved) % kleiner" : "Same picture. \(saved) % smaller.", CGFloat(M), 34, 54, .white, bold: true)
    text(de ? "Ein Foto, wie es aus der Kamera kommt (6 Megapixel, JPEG Qualität 95), mit dem Profil „standard“ verkleinert. Pixelmaße, Farbprofil und Metadaten bleiben. Ausschnitte 1:1."
             : "A photo as it comes out of the camera (6 megapixels, JPEG quality 95), shrunk with the “standard” profile. Pixel size, color profile and metadata stay. Crops at 1:1.",
         CGFloat(M), 116, 23, rgb(255, 255, 255, 0.95), width: CGFloat(W - 2 * M))

    let cols: [(String, String, NSColor)] = [
        (de ? "Original" : "Original", "JPEG · \(kb(inBytes))", muted),
        ("TIU Compressed JPG", "JPEG · \(kb(outBytes))", accent),
        (de ? "Unterschied ×8" : "Difference ×8", de ? "grau = gleich" : "gray = identical", muted),
    ]
    for (i, c) in cols.enumerated() {
        let x = CGFloat(M + i * (CW + GAP))
        text(c.0, x, CGFloat(HEAD + 20), 30, c.2, bold: true, width: CGFloat(CW), align: .center)
        text(c.1, x, CGFloat(HEAD + 58), 22, i == 1 ? accent2 : muted, bold: i == 1, width: CGFloat(CW), align: .center)
    }
    var y = HEAD + COLHEAD
    for (r, name) in rows.enumerated() {
        for (i, v) in ["original", "compressed", "difference"].enumerated() {
            let img = NSImage(contentsOf: cmp.appendingPathComponent("\(name)-\(v).png"))!
            let x = CGFloat(M + i * (CW + GAP))
            let rect = NSRect(x: x, y: CGFloat(y), width: CGFloat(CW), height: CGFloat(heights[r]))
            NSGraphicsContext.current!.imageInterpolation = .none
            img.draw(in: rect, from: .zero, operation: .sourceOver, fraction: 1, respectFlipped: true, hints: nil)
            (i == 1 ? accent : rgb(0xD8, 0xCC, 0xCD)).setStroke()
            let b = NSBezierPath(rect: rect.insetBy(dx: -1.5, dy: -1.5)); b.lineWidth = i == 1 ? 4 : 2; b.stroke()
        }
        y += heights[r] + ROWGAP
    }
    text(de ? "Fiktives, erzeugtes Beispielfoto (--example sample_photo). Der Unterschied besteht fast nur aus Sensorrauschen, das das Auge nicht als Bildinhalt wahrnimmt."
             : "Fictitious generated sample photo (--example sample_photo). The difference is almost only sensor noise, which the eye doesn't see as picture content.",
         CGFloat(M), CGFloat(H - FOOT + 12), 20, muted, width: CGFloat(W - 2 * M))
    NSGraphicsContext.restoreGraphicsState()
    let out = dir.appendingPathComponent("comparison-\(lang).png")
    try! rep.representation(using: .png, properties: [:])!.write(to: out)
    print(out.path)
}

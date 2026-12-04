// Erzeugt das Vorschaubild für geteilte Links (GitHub „Social preview“, 1280×640).
// Aufbau wie bei Compressed PDF.
//
// Aufruf (nur macOS):  swift scripts/social-preview.swift [Ziel.png]
//   Default: docs/images/social-preview.png
// Nutzt assets/icon.png und die Ausschnitte aus docs/images/comparison/ (siehe comparison-image.swift).

import AppKit

let root = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent()
let out = CommandLine.arguments.count > 1 ? URL(fileURLWithPath: CommandLine.arguments[1]) : root.appendingPathComponent("docs/images/social-preview.png")
let W = 1280, H = 640
let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: W, pixelsHigh: H, bitsPerSample: 8, samplesPerPixel: 4,
                           hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
NSGraphicsContext.saveGraphicsState()
NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
func rgb(_ r: Int, _ g: Int, _ b: Int, _ a: CGFloat = 1) -> NSColor {
    NSColor(srgbRed: CGFloat(r) / 255, green: CGFloat(g) / 255, blue: CGFloat(b) / 255, alpha: a)
}
NSGradient(colors: [rgb(0x8E, 0x12, 0x1F), rgb(0xB7, 0x1C, 0x2C), rgb(0xE8, 0x5D, 0x3A)])!.draw(in: NSRect(x: 0, y: 0, width: W, height: H), angle: -25)

/// Text mit linker unterer Ecke bei (x, y) (Ursprung unten links).
func text(_ s: String, _ x: CGFloat, _ y: CGFloat, _ size: CGFloat, _ c: NSColor, _ w: NSFont.Weight = .regular) {
    NSAttributedString(string: s, attributes: [.font: NSFont.systemFont(ofSize: size, weight: w), .foregroundColor: c])
        .draw(at: NSPoint(x: x, y: y))
}
// Icon und Titel (Koordinaten von unten)
if let icon = NSImage(contentsOf: root.appendingPathComponent("assets/icon.png")) {
    icon.draw(in: NSRect(x: 64, y: H - 64 - 150, width: 150, height: 150))
}
text("TIU Compressed JPG", 232, CGFloat(H) - 145, 50, .white, .heavy)
text("Smart perceptual JPEG optimization", 236, CGFloat(H) - 190, 30, rgb(255, 225, 205), .semibold)
text("Photos often 50–75 % smaller.\nNo visible difference, same pixel size.\nFree, open source, offline.", 64, 90, 30, rgb(255, 255, 255, 0.95), .medium)
// Ausschnitte: Original (oben) gegen TIU Compressed JPG (unten), mit Größen
let cmp = root.appendingPathComponent("docs/images/comparison")
func mb(_ name: String) -> String {
    let a = try? FileManager.default.attributesOfItem(atPath: root.appendingPathComponent("docs/sample/\(name)").path)
    let b = (a?[.size] as? NSNumber)?.doubleValue ?? 0
    return b >= 1_048_576 ? String(format: "%.2f MB", b / 1_048_576) : String(format: "%.0f KB", b / 1024)
}
for (i, (name, label)) in [("barn-original", "Original · \(mb("sample-photo.jpg"))"), ("barn-compressed", "TIU Compressed JPG · \(mb("sample-photo_c.jpg"))")].enumerated() {
    guard let img = NSImage(contentsOf: cmp.appendingPathComponent("\(name).png")) else { continue }
    let r = NSRect(x: 790, y: 300 - i * 262, width: 440, height: 184)
    rgb(255, 255, 255, 0.15).setFill(); NSBezierPath(roundedRect: r.insetBy(dx: -8, dy: -8), xRadius: 12, yRadius: 12).fill()
    img.draw(in: r, from: NSRect(x: 0, y: 40, width: 440, height: 184), operation: .sourceOver, fraction: 1)
    text(label, r.minX, r.maxY + 12, 22, .white, .semibold)
}
NSGraphicsContext.restoreGraphicsState()
try! rep.representation(using: .png, properties: [:])!.write(to: out)
let jpg = out.deletingPathExtension().appendingPathExtension("jpg")
try! rep.representation(using: .jpeg, properties: [.compressionFactor: 0.88])!.write(to: jpg)
print(out.path)

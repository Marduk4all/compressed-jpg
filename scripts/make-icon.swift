// Programm-Icon von TIU Compressed JPG und die Entwürfe dazu (rote Palette wie
// Compressed PDF: eine dunkle Hydraulikpresse drückt den Schriftzug „JPG“ flach).
// Herkunft: Compressed PDF, `scripts/make-icon.swift` (MIT OR Apache-2.0), Entwurf H2.
//
// Alle Entwürfe zum Vergleich (inkl. 128/64/32/16 px):
//   swift scripts/make-icon.swift [Zielordner]   (Default: out/icons)
// Gewähltes Icon nach assets/ (icon.png 1024 und icon-256.png):
//   swift scripts/make-icon.swift --assets [Entwurf]   (Default: Q6)

import AppKit

let root = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent()
let args = Array(CommandLine.arguments.dropFirst())
let assetsMode = args.first == "--assets"
let chosen = assetsMode && args.count > 1 ? args[1].uppercased() : "Q6"
let outDir = !assetsMode && !args.isEmpty ? URL(fileURLWithPath: args[0]) : root.appendingPathComponent("out/icons")
try? FileManager.default.createDirectory(at: outDir, withIntermediateDirectories: true)

func rgb(_ r: Int, _ g: Int, _ b: Int, _ a: CGFloat = 1) -> NSColor {
    NSColor(srgbRed: CGFloat(r) / 255, green: CGFloat(g) / 255, blue: CGFloat(b) / 255, alpha: a)
}
// Karmin (ACCENT) → Zinnober (ACCENT2), wie Compressed PDF
let top = rgb(0xB7, 0x1C, 0x2C), bottom = rgb(0xE8, 0x5D, 0x3A), white = NSColor.white
let ink = rgb(0x2A, 0x1E, 0x20), sun = rgb(0xFF, 0xC8, 0x57)

/// Canvas 1024 × 1024, Ursprung oben links.
func render(_ draw: (CGContext) -> Void) -> NSBitmapImageRep {
    let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: 1024, pixelsHigh: 1024, bitsPerSample: 8, samplesPerPixel: 4,
                               hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    NSGraphicsContext.saveGraphicsState()
    let g = NSGraphicsContext(bitmapImageRep: rep)!
    NSGraphicsContext.current = g
    let cg = g.cgContext
    cg.translateBy(x: 0, y: 1024); cg.scaleBy(x: 1, y: -1)
    NSGraphicsContext.current = NSGraphicsContext(cgContext: cg, flipped: true)
    // Schatten + Körper (Apple-Raster 824 px)
    cg.saveGState()
    cg.setShadow(offset: CGSize(width: 0, height: -12), blur: 28, color: NSColor(white: 0, alpha: 0.28).cgColor)
    top.setFill(); NSBezierPath(roundedRect: NSRect(x: 100, y: 100, width: 824, height: 824), xRadius: 185, yRadius: 185).fill()
    cg.restoreGState()
    let body = NSBezierPath(roundedRect: NSRect(x: 100, y: 100, width: 824, height: 824), xRadius: 185, yRadius: 185)
    NSGradient(colors: [top, rgb(0xCC, 0x2F, 0x33), bottom])!.draw(in: body, angle: -70)
    draw(cg)
    NSGraphicsContext.restoreGraphicsState()
    return rep
}

func shadowed(_ cg: CGContext, _ blur: CGFloat = 24, _ a: CGFloat = 0.25, _ f: () -> Void) {
    cg.saveGState()
    cg.setShadow(offset: CGSize(width: 0, height: -10), blur: blur, color: NSColor(white: 0, alpha: a).cgColor)
    f()
    cg.restoreGState()
}

/// Presse: oben Zylinder, Kolbenstange, Pressplatte; unten Pressplatte und Sockel.
/// `drop` senkt die obere Platte (Kolbenstange fährt entsprechend aus).
func press(_ cg: CGContext, steel: Bool, drop: CGFloat = 0) {
    let metal = steel ? [rgb(250, 246, 246), rgb(214, 204, 206), rgb(176, 164, 167)] : [rgb(96, 30, 36), rgb(70, 18, 24), rgb(52, 12, 18)]
    func part(_ r: NSRect, _ rad: CGFloat) {
        let p = NSBezierPath(roundedRect: r, xRadius: rad, yRadius: rad)
        shadowed(cg, 14, 0.28) { metal[1].setFill(); p.fill() }
        NSGradient(colors: metal)!.draw(in: p, angle: 90)
    }
    part(NSRect(x: 472, y: 200, width: 80, height: 100 + drop), 10)   // Kolbenstange
    part(NSRect(x: 392, y: 118, width: 240, height: 92), 22)           // Zylinder
    part(NSRect(x: 214, y: 292 + drop, width: 596, height: 74), 20)    // obere Platte
    part(NSRect(x: 214, y: 660, width: 596, height: 74), 20)           // untere Platte
    part(NSRect(x: 300, y: 726, width: 424, height: 96), 22)           // Sockel
}

/// Bewegungslinien über der oberen Platte (Platte fährt nach unten).
func motion(_ cg: CGContext, plateTop: CGFloat) {
    cg.saveGState()
    cg.setLineCap(.round)
    for (x, len) in [(262.0, 70.0), (330.0, 46.0), (694.0, 46.0), (762.0, 70.0)] as [(CGFloat, CGFloat)] {
        cg.setStrokeColor(NSColor(white: 1, alpha: 0.85).cgColor)
        cg.setLineWidth(18)
        cg.move(to: CGPoint(x: x, y: plateTop - 26 - len))
        cg.addLine(to: CGPoint(x: x, y: plateTop - 26))
        cg.strokePath()
    }
    cg.restoreGState()
}

/// Kurze Striche links und rechts der Schrift: wird seitlich herausgedrückt.
func squeeze(_ cg: CGContext, y: CGFloat) {
    cg.saveGState()
    cg.setLineCap(.round)
    cg.setStrokeColor(NSColor(white: 1, alpha: 0.9).cgColor)
    cg.setLineWidth(14)
    for (x0, x1, dy) in [(196.0, 150.0, -34.0), (196.0, 140.0, 0.0), (196.0, 150.0, 34.0),
                         (828.0, 874.0, -34.0), (828.0, 884.0, 0.0), (828.0, 874.0, 34.0)] as [(CGFloat, CGFloat, CGFloat)] {
        cg.move(to: CGPoint(x: x0, y: y + dy))
        cg.addLine(to: CGPoint(x: x1, y: y + dy * 1.4))
        cg.strokePath()
    }
    cg.restoreGState()
}

/// Foto-Symbol (weißer Rahmen, Sonne, zwei Berge) im Rechteck `r`.
func photo(_ cg: CGContext, _ r: NSRect, frame: CGFloat, sky: NSColor = rgb(0xCF, 0xEB, 0xFA)) {
    let rad = min(r.height, r.width) * 0.12
    let outer = NSBezierPath(roundedRect: r, xRadius: rad, yRadius: rad)
    shadowed(cg, 18, 0.3) { white.setFill(); outer.fill() }
    let inner = r.insetBy(dx: frame, dy: frame)
    let clip = NSBezierPath(roundedRect: inner, xRadius: rad * 0.5, yRadius: rad * 0.5)
    cg.saveGState(); clip.addClip()
    sky.setFill(); inner.fill()
    // Sonne
    let sr = inner.height * 0.2
    sun.setFill()
    NSBezierPath(ovalIn: NSRect(x: inner.maxX - inner.width * 0.26 - sr, y: inner.minY + inner.height * 0.16, width: 2 * sr, height: 2 * sr)).fill()
    // Berge (hinten hell, vorne Akzent)
    func mountain(_ x0: CGFloat, _ peakX: CGFloat, _ peakY: CGFloat, _ x1: CGFloat, _ c: NSColor) {
        let p = NSBezierPath()
        p.move(to: NSPoint(x: x0, y: inner.maxY))
        p.line(to: NSPoint(x: peakX, y: peakY))
        p.line(to: NSPoint(x: x1, y: inner.maxY))
        p.close(); c.setFill(); p.fill()
    }
    mountain(inner.minX + inner.width * 0.25, inner.minX + inner.width * 0.66, inner.minY + inner.height * 0.38, inner.maxX + inner.width * 0.2, bottom)
    mountain(inner.minX - inner.width * 0.15, inner.minX + inner.width * 0.3, inner.minY + inner.height * 0.22, inner.minX + inner.width * 0.85, top)
    cg.restoreGState()
}

func boldXY(_ s: String, _ size: CGFloat, _ c: NSColor, center p: NSPoint, sx: CGFloat, sy: CGFloat) {
    let a = NSAttributedString(string: s, attributes: [.font: NSFont.systemFont(ofSize: size, weight: .black), .foregroundColor: c, .kern: -6])
    let sz = a.size()
    let cg = NSGraphicsContext.current!.cgContext
    cg.saveGState(); cg.translateBy(x: p.x, y: p.y); cg.scaleBy(x: sx, y: sy)
    a.draw(at: NSPoint(x: -sz.width / 2, y: -sz.height / 2))
    cg.restoreGState()
}

func arrow(from a: NSPoint, to b: NSPoint, width: CGFloat, head: CGFloat, color: NSColor) {
    let dx = b.x - a.x, dy = b.y - a.y, len = (dx * dx + dy * dy).squareRoot()
    let ux = dx / len, uy = dy / len, nx = -uy, ny = ux
    let base = NSPoint(x: b.x - ux * head, y: b.y - uy * head)
    let p = NSBezierPath()
    p.move(to: NSPoint(x: a.x + nx * width / 2, y: a.y + ny * width / 2))
    p.line(to: NSPoint(x: base.x + nx * width / 2, y: base.y + ny * width / 2))
    p.line(to: NSPoint(x: base.x + nx * head * 0.7, y: base.y + ny * head * 0.7))
    p.line(to: b)
    p.line(to: NSPoint(x: base.x - nx * head * 0.7, y: base.y - ny * head * 0.7))
    p.line(to: NSPoint(x: base.x - nx * width / 2, y: base.y - ny * width / 2))
    p.line(to: NSPoint(x: a.x - nx * width / 2, y: a.y - ny * width / 2))
    p.close(); color.setFill(); p.fill()
}

var icons: [(String, String, NSBitmapImageRep)] = []
// P3 – bisheriger Entwurf: Presse offen, „JPG“ leicht gestaucht
icons.append(("P3", "Press + JPG (open)", render { cg in
    press(cg, steel: false)
    boldXY("JPG", 320, white, center: NSPoint(x: 512, y: 513), sx: 1.16, sy: 0.54)
}))
// Q1 – Platte fährt herunter: Bewegungslinien, Schrift stärker gestaucht
icons.append(("Q1", "Pressing, motion lines", render { cg in
    press(cg, steel: false, drop: 84)
    motion(cg, plateTop: 292 + 84)
    boldXY("JPG", 320, white, center: NSPoint(x: 512, y: 555), sx: 1.18, sy: 0.4)
}))
// Q2 – Platte liegt auf der Schrift: „JPG“ breit gequetscht, Bewegungslinien
icons.append(("Q2", "Pressing down, touching", render { cg in
    press(cg, steel: false, drop: 160)
    motion(cg, plateTop: 292 + 160)
    boldXY("JPG", 320, white, center: NSPoint(x: 512, y: 586), sx: 1.24, sy: 0.5)
}))
// Q3 – wie Q2 ohne Bewegungslinien (ruhiger)
icons.append(("Q3", "Pressed, touching", render { cg in
    press(cg, steel: false, drop: 160)
    boldXY("JPG", 320, white, center: NSPoint(x: 512, y: 586), sx: 1.24, sy: 0.5)
}))
// Q4 – wie Q2, Bewegungslinien kräftiger und länger
icons.append(("Q4", "Pressing down, strong motion", render { cg in
    press(cg, steel: false, drop: 160)
    motion(cg, plateTop: 292 + 160)
    motion(cg, plateTop: 292 + 160 - 70)
    boldXY("JPG", 320, white, center: NSPoint(x: 512, y: 586), sx: 1.24, sy: 0.5)
}))
// Q5 – wie Q4, aber „JPG“ in normalen Proportionen (nicht gestaucht):
// Platte sitzt auf der Schrift, kräftige Bewegungslinien
icons.append(("Q5", "Q4, text not squashed", render { cg in
    press(cg, steel: false, drop: 40)
    motion(cg, plateTop: 292 + 40)
    motion(cg, plateTop: 292 + 40 - 70)
    boldXY("JPG", 320, white, center: NSPoint(x: 512, y: 520), sx: 1.0, sy: 1.0)
}))
// Q6 – wie Q5, Schrift etwas größer, berührt beide Platten
icons.append(("Q6", "Q4, text not squashed, larger", render { cg in
    press(cg, steel: false, drop: 30)
    motion(cg, plateTop: 292 + 30)
    motion(cg, plateTop: 292 + 30 - 70)
    boldXY("JPG", 352, white, center: NSPoint(x: 512, y: 517), sx: 1.0, sy: 1.0)
}))

func png(_ rep: NSBitmapImageRep) -> Data { rep.representation(using: .png, properties: [:])! }
func scaled(_ rep: NSBitmapImageRep, _ px: Int) -> NSBitmapImageRep {
    let small = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: px, pixelsHigh: px, bitsPerSample: 8, samplesPerPixel: 4,
                                 hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: small)
    NSGraphicsContext.current!.imageInterpolation = .high
    NSImage(cgImage: rep.cgImage!, size: NSSize(width: 1024, height: 1024)).draw(in: NSRect(x: 0, y: 0, width: px, height: px))
    NSGraphicsContext.restoreGraphicsState()
    return small
}

if assetsMode {
    guard let rep = icons.first(where: { $0.0 == chosen })?.2 else {
        FileHandle.standardError.write("Unbekannter Entwurf \(chosen)\n".data(using: .utf8)!); exit(1)
    }
    let assets = root.appendingPathComponent("assets")
    try? FileManager.default.createDirectory(at: assets, withIntermediateDirectories: true)
    try! png(rep).write(to: assets.appendingPathComponent("icon.png"))
    try! png(scaled(rep, 256)).write(to: assets.appendingPathComponent("icon-256.png"))
    print(assets.appendingPathComponent("icon.png").path)
    exit(0)
}

// Übersicht: je Entwurf groß + 128/64/32/16 px
let cell: CGFloat = 300, pad: CGFloat = 36, labelH: CGFloat = 60
let sizes: [CGFloat] = [128, 64, 32, 16]
let rowH = cell + labelH + pad
let W = Int(pad + cell + pad + sizes.reduce(0, +) + CGFloat(sizes.count) * pad + pad)
let H = Int(CGFloat(icons.count) * rowH + pad)
let sheet = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: W, pixelsHigh: H, bitsPerSample: 8, samplesPerPixel: 4,
                             hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
NSGraphicsContext.saveGraphicsState()
NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: sheet)
NSGraphicsContext.current!.imageInterpolation = .high
rgb(0xFC, 0xF7, 0xF7).setFill(); NSRect(x: 0, y: 0, width: W, height: H).fill()
for (k, (id, name, rep)) in icons.enumerated() {
    let img = NSImage(cgImage: rep.cgImage!, size: NSSize(width: 1024, height: 1024))
    let y = CGFloat(H) - CGFloat(k + 1) * rowH
    img.draw(in: NSRect(x: pad, y: y + labelH, width: cell, height: cell))
    var x = pad + cell + pad
    for sz in sizes {
        img.draw(in: NSRect(x: x, y: y + labelH + (cell - sz) / 2, width: sz, height: sz))
        x += sz + pad
    }
    NSAttributedString(string: "\(id) – \(name)", attributes: [.font: NSFont.systemFont(ofSize: 26, weight: .semibold), .foregroundColor: ink]).draw(at: NSPoint(x: pad, y: y + 14))
}
NSGraphicsContext.restoreGraphicsState()
try! png(sheet).write(to: outDir.appendingPathComponent("overview.png"))
for (id, _, rep) in icons { try! png(rep).write(to: outDir.appendingPathComponent("icon-\(id.lowercased()).png")) }
print(outDir.appendingPathComponent("overview.png").path)

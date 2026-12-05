// Draws Utter's app icon (macOS template: 1024 canvas, 824 squircle body, 100 margin)
// and the monochrome menu bar mark. Usage: icon <out-dir> [aurora|sunset]
import AppKit

let outDir = URL(fileURLWithPath: CommandLine.arguments[1])
let palette = CommandLine.arguments.count > 2 ? CommandLine.arguments[2] : "aurora"

func rgb(_ hex: UInt32, _ a: CGFloat = 1) -> CGColor {
    CGColor(srgbRed: CGFloat((hex >> 16) & 0xff) / 255, green: CGFloat((hex >> 8) & 0xff) / 255, blue: CGFloat(hex & 0xff) / 255, alpha: a)
}

// Apple's continuous-corner rounded rect.
func squircle(_ r0: CGRect, _ r: CGFloat) -> CGPath {
    let a: CGFloat = 1.52866483, b: CGFloat = 1.08849323, c: CGFloat = 0.86840689, d: CGFloat = 0.63149399
    let e: CGFloat = 0.07491100, f: CGFloat = 0.37282401, g: CGFloat = 0.16905956, h: CGFloat = 0.02447981
    let x = r0.minX, y = r0.minY, R = r0.maxX, B = r0.maxY
    let p = CGMutablePath()
    p.move(to: CGPoint(x: x + a * r, y: y))
    p.addLine(to: CGPoint(x: R - a * r, y: y))
    p.addCurve(to: CGPoint(x: R - d * r, y: y + e * r), control1: CGPoint(x: R - b * r, y: y), control2: CGPoint(x: R - c * r, y: y + h * r))
    p.addCurve(to: CGPoint(x: R - e * r, y: y + d * r), control1: CGPoint(x: R - f * r, y: y + g * r), control2: CGPoint(x: R - g * r, y: y + f * r))
    p.addCurve(to: CGPoint(x: R, y: y + a * r), control1: CGPoint(x: R - h * r, y: y + c * r), control2: CGPoint(x: R, y: y + b * r))
    p.addLine(to: CGPoint(x: R, y: B - a * r))
    p.addCurve(to: CGPoint(x: R - e * r, y: B - d * r), control1: CGPoint(x: R, y: B - b * r), control2: CGPoint(x: R - h * r, y: B - c * r))
    p.addCurve(to: CGPoint(x: R - d * r, y: B - e * r), control1: CGPoint(x: R - g * r, y: B - f * r), control2: CGPoint(x: R - f * r, y: B - g * r))
    p.addCurve(to: CGPoint(x: R - a * r, y: B), control1: CGPoint(x: R - c * r, y: B - h * r), control2: CGPoint(x: R - b * r, y: B))
    p.addLine(to: CGPoint(x: x + a * r, y: B))
    p.addCurve(to: CGPoint(x: x + d * r, y: B - e * r), control1: CGPoint(x: x + b * r, y: B), control2: CGPoint(x: x + c * r, y: B - h * r))
    p.addCurve(to: CGPoint(x: x + e * r, y: B - d * r), control1: CGPoint(x: x + f * r, y: B - g * r), control2: CGPoint(x: x + g * r, y: B - f * r))
    p.addCurve(to: CGPoint(x: x, y: B - a * r), control1: CGPoint(x: x + h * r, y: B - c * r), control2: CGPoint(x: x, y: B - b * r))
    p.addLine(to: CGPoint(x: x, y: y + a * r))
    p.addCurve(to: CGPoint(x: x + e * r, y: y + d * r), control1: CGPoint(x: x, y: y + b * r), control2: CGPoint(x: x + h * r, y: y + c * r))
    p.addCurve(to: CGPoint(x: x + d * r, y: y + e * r), control1: CGPoint(x: x + g * r, y: y + f * r), control2: CGPoint(x: x + f * r, y: y + g * r))
    p.addCurve(to: CGPoint(x: x + a * r, y: y), control1: CGPoint(x: x + c * r, y: y + h * r), control2: CGPoint(x: x + b * r, y: y))
    p.closeSubpath()
    return p
}

// The mark, in a y-down 1024 space: a mic capsule held by a U, both centred on (512, cy).
struct Mark {
    static let cx: CGFloat = 512, cy: CGFloat = 534
    static let radius: CGFloat = 180      // U centre line
    static let stroke: CGFloat = 92
    static let capsuleWidth: CGFloat = 140
    static let capsuleHeight: CGFloat = 340
    static let stemTop: CGFloat = 494

    static func path() -> CGPath {
        let u = CGMutablePath()
        u.move(to: CGPoint(x: cx - radius, y: stemTop))
        u.addLine(to: CGPoint(x: cx - radius, y: cy))
        u.addArc(center: CGPoint(x: cx, y: cy), radius: radius, startAngle: .pi, endAngle: 0, clockwise: true)
        u.addLine(to: CGPoint(x: cx + radius, y: stemTop))
        let outline = u.copy(strokingWithWidth: stroke, lineCap: .round, lineJoin: .round, miterLimit: 10)
        let capsule = CGPath(roundedRect: CGRect(x: cx - capsuleWidth / 2, y: cy + capsuleWidth / 2 - capsuleHeight,
                                                 width: capsuleWidth, height: capsuleHeight),
                             cornerWidth: capsuleWidth / 2, cornerHeight: capsuleWidth / 2, transform: nil)
        let all = CGMutablePath()
        all.addPath(outline)
        all.addPath(capsule)
        return all
    }
}

func context(_ size: Int) -> CGContext {
    let ctx = CGContext(data: nil, width: size, height: size, bitsPerComponent: 8, bytesPerRow: 0,
                        space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    ctx.interpolationQuality = .high
    // y-down, 1024 units, so the drawing code reads like the SVG.
    let s = CGFloat(size) / 1024
    ctx.translateBy(x: 0, y: CGFloat(size))
    ctx.scaleBy(x: s, y: -s)
    return ctx
}

func save(_ ctx: CGContext, _ name: String) {
    let rep = NSBitmapImageRep(cgImage: ctx.makeImage()!)
    try! rep.representation(using: .png, properties: [:])!.write(to: outDir.appendingPathComponent(name))
}

func gradient(_ colors: [CGColor], _ locations: [CGFloat]) -> CGGradient {
    CGGradient(colorsSpace: CGColorSpace(name: CGColorSpace.sRGB), colors: colors as CFArray, locations: locations)!
}

let palettes: [String: ([CGColor], CGColor)] = [
    // body stops, mark shadow tint
    "aurora": ([rgb(0x7AE6FF), rgb(0x3D7DFF), rgb(0x6A35FF)], rgb(0x1A1170, 0.42)),
    "sunset": ([rgb(0xFFC26E), rgb(0xFF5A79), rgb(0x9A36FF)], rgb(0x5A0D3E, 0.40)),
]

func drawIcon(size: Int) -> CGContext {
    let ctx = context(size)
    let (stops, markShadow) = palettes[palette]!
    let body = squircle(CGRect(x: 100, y: 100, width: 824, height: 824), 185)

    // Soft shadow under the whole tile, inside the 100 px margin.
    ctx.saveGState()
    ctx.setShadow(offset: CGSize(width: 0, height: -10 * CGFloat(size) / 1024), blur: 26 * CGFloat(size) / 1024, color: rgb(0x000000, 0.32))
    ctx.addPath(body); ctx.setFillColor(stops[1]); ctx.fillPath()
    ctx.restoreGState()

    ctx.saveGState()
    ctx.addPath(body); ctx.clip()
    // Main diagonal gradient.
    ctx.drawLinearGradient(gradient(stops, [0, 0.5, 1]), start: CGPoint(x: 170, y: 110), end: CGPoint(x: 854, y: 914), options: [.drawsBeforeStartLocation, .drawsAfterEndLocation])
    // Light from the top left.
    ctx.drawRadialGradient(gradient([rgb(0xFFFFFF, 0.34), rgb(0xFFFFFF, 0)], [0, 1]), startCenter: CGPoint(x: 290, y: 160), startRadius: 0, endCenter: CGPoint(x: 290, y: 160), endRadius: 660, options: [])
    // A little depth at the bottom.
    ctx.drawLinearGradient(gradient([rgb(0x000000, 0), rgb(0x0A0530, 0.16)], [0, 1]), start: CGPoint(x: 512, y: 560), end: CGPoint(x: 512, y: 924), options: [])
    // Glass edge: a thin light line just inside the rim, brightest at the top.
    ctx.saveGState()
    ctx.addPath(body)
    ctx.setLineWidth(6)
    ctx.replacePathWithStrokedPath()
    ctx.clip()
    ctx.drawLinearGradient(gradient([rgb(0xFFFFFF, 0.55), rgb(0xFFFFFF, 0.06), rgb(0xFFFFFF, 0.14)], [0, 0.55, 1]), start: CGPoint(x: 512, y: 100), end: CGPoint(x: 512, y: 924), options: [])
    ctx.restoreGState()

    // The mark: a coloured soft shadow, then a white face with a hint of cool at the bottom.
    let mark = Mark.path()
    ctx.saveGState()
    ctx.setShadow(offset: CGSize(width: 0, height: -18 * CGFloat(size) / 1024), blur: 40 * CGFloat(size) / 1024, color: markShadow)
    ctx.addPath(mark); ctx.setFillColor(rgb(0xFFFFFF)); ctx.fillPath()
    ctx.restoreGState()
    ctx.saveGState()
    ctx.addPath(mark); ctx.clip()
    ctx.drawLinearGradient(gradient([rgb(0xFFFFFF), rgb(0xEEF1FF)], [0, 1]), start: CGPoint(x: 512, y: 260), end: CGPoint(x: 512, y: 770), options: [])
    ctx.restoreGState()
    ctx.restoreGState()
    return ctx
}

save(drawIcon(size: 1024), "icon-\(palette).png")

// Menu bar mark: black on transparent, used as a template image (macOS tints it).
// The mark spans 264...760 vertically and 286...738 horizontally; crop to that with even padding.
for (size, name) in [(18, "tray.png"), (36, "tray@2x.png"), (54, "tray@3x.png")] {
    let ctx = CGContext(data: nil, width: size, height: size, bitsPerComponent: 8, bytesPerRow: 0,
                        space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    let side: CGFloat = 520   // a little over the mark's 496-unit height
    let s = CGFloat(size) / side
    ctx.translateBy(x: 0, y: CGFloat(size))
    ctx.scaleBy(x: s, y: -s)
    ctx.translateBy(x: -(512 - side / 2), y: -(512 - side / 2))
    ctx.addPath(Mark.path())
    ctx.setFillColor(rgb(0x000000))
    ctx.fillPath()
    save(ctx, name)
}
print("ok")

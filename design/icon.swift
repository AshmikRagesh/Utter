// Utter icon: a bold, geometric microphone speaking (capsule, holder, stem, base and a sound
// arc on each side), built from solid shapes in tones of one blue, on a white tile with a
// soft blue rim and a little depth.
// Follows Apple's macOS template: 1024 canvas, 824 square with smoothed corners, 100 margin,
// shadow inside the canvas. The mark sits inside the central ~560 px so it survives the
// small sizes (16/32 px) and the menu bar.
// Usage: icon <out-dir> <palette> [name] [rim|plain]
//   palettes: white (Utter), cobalt, night.
// Writes the app icon ([name], default icon-<palette>.png), logo.png for the window and
// tray.png for the menu bar.
import AppKit

let args = CommandLine.arguments
let outDir = URL(fileURLWithPath: args[1])
let paletteName = args[2]
let fileName = args.count > 3 ? args[3] : "icon-\(paletteName).png"
let withRim = args.count > 4 ? args[4] != "plain" : true

func rgb(_ hex: UInt32, _ a: CGFloat = 1) -> CGColor {
    CGColor(srgbRed: CGFloat((hex >> 16) & 0xff) / 255, green: CGFloat((hex >> 8) & 0xff) / 255, blue: CGFloat(hex & 0xff) / 255, alpha: a)
}
let sRGB = CGColorSpace(name: CGColorSpace.sRGB)!
func gradient(_ colors: [CGColor], _ locations: [CGFloat]? = nil) -> CGGradient {
    CGGradient(colorsSpace: sRGB, colors: colors as CFArray, locations: locations)!
}

/// Rounded square with smoothed ("continuous") corners: Figma's construction at 60% smoothing,
/// which is how Apple's icon shape is usually reproduced. Sampled densely, y-down.
func squircle(_ r0: CGRect, _ R: CGFloat, smoothing sm: CGFloat = 0.6) -> CGPath {
    let rad = { (deg: CGFloat) in deg * .pi / 180 }
    let p = (1 + sm) * R
    let arcMeasure = 90 * (1 - sm)
    let L = sin(rad(arcMeasure / 2)) * R * sqrt(2)
    let alpha = (90 - arcMeasure) / 2
    let p34 = R * tan(rad(alpha / 2))
    let beta = 45 * sm
    let c = p34 * cos(rad(beta)), d = c * tan(rad(beta))
    let b = (p - L - c - d) / 3, a = 2 * b
    func cubic(_ p0: CGPoint, _ p1: CGPoint, _ p2: CGPoint, _ p3: CGPoint, _ n: Int) -> [CGPoint] {
        (1...n).map { i in
            let t = CGFloat(i) / CGFloat(n), u = 1 - t
            return CGPoint(x: u*u*u*p0.x + 3*u*u*t*p1.x + 3*u*t*t*p2.x + t*t*t*p3.x,
                           y: u*u*u*p0.y + 3*u*u*t*p1.y + 3*u*t*t*p2.y + t*t*t*p3.y)
        }
    }
    // One corner (top right, corner at origin, y down), as points.
    let s0 = CGPoint(x: -p, y: 0)
    let p3 = CGPoint(x: s0.x + a + b + c, y: d)
    var corner = [s0]
    corner += cubic(s0, CGPoint(x: s0.x + a, y: 0), CGPoint(x: s0.x + a + b, y: 0), p3, 40)
    let centre = CGPoint(x: -R, y: R)
    let q0 = CGPoint(x: p3.x + L, y: p3.y + L)
    let t1 = atan2(p3.y - centre.y, p3.x - centre.x), t2 = atan2(q0.y - centre.y, q0.x - centre.x)
    corner += (1...40).map { i in let t = t1 + (t2 - t1) * CGFloat(i) / 40; return CGPoint(x: centre.x + R * cos(t), y: centre.y + R * sin(t)) }
    corner += cubic(q0, CGPoint(x: q0.x + d, y: q0.y + c), CGPoint(x: q0.x + d, y: q0.y + b + c), CGPoint(x: 0, y: p), 40)
    // The same corner, rotated, at each of the four corners, clockwise.
    let path = CGMutablePath()
    let origins = [CGPoint(x: r0.maxX, y: r0.minY), CGPoint(x: r0.maxX, y: r0.maxY),
                   CGPoint(x: r0.minX, y: r0.maxY), CGPoint(x: r0.minX, y: r0.minY)]
    var first = true
    for (k, origin) in origins.enumerated() {
        for q in corner {
            var v = q
            for _ in 0..<k { v = CGPoint(x: -v.y, y: v.x) }
            let pt = CGPoint(x: origin.x + v.x, y: origin.y + v.y)
            if first { path.move(to: pt); first = false } else { path.addLine(to: pt) }
        }
    }
    path.closeSubpath()
    return path
}

// ---------- the mark: solid shapes, y-down, 1024 space ----------
// Each part is a filled outline so the same shapes fill the app icon (in tones) and the
// menu bar template (in one color).
struct Mark { let capsule, capsuleShade, holder, stem, base, arcs: CGPath }

func stroked(_ p: CGPath, _ w: CGFloat) -> CGPath {
    p.copy(strokingWithWidth: w, lineCap: .round, lineJoin: .round, miterLimit: 10)
}

func makeMark() -> Mark {
    let cx: CGFloat = 512
    // Capsule: the mic head, a pill.
    let head = CGRect(x: cx - 86, y: 238, width: 172, height: 300)
    let capsule = CGPath(roundedRect: head, cornerWidth: 86, cornerHeight: 86, transform: nil)
    // Its right half, a shade deeper, so the head reads as round (a lit cylinder).
    let shade = CGMutablePath()
    shade.addRect(CGRect(x: cx, y: head.minY - 1, width: head.width / 2 + 1, height: head.height + 2))
    // Holder: a thick U around the head's lower half.
    let r: CGFloat = 150, uTop: CGFloat = 418, uCentre = CGPoint(x: cx, y: 470)
    let u = CGMutablePath()
    u.move(to: CGPoint(x: cx - r, y: uTop))
    u.addLine(to: CGPoint(x: cx - r, y: uCentre.y))
    u.addArc(center: uCentre, radius: r, startAngle: .pi, endAngle: 0, clockwise: true)
    u.addLine(to: CGPoint(x: cx + r, y: uTop))
    let holder = stroked(u, 58)
    // Stem and base.
    let stemTop = uCentre.y + r
    let stem = CGPath(rect: CGRect(x: cx - 29, y: stemTop, width: 58, height: 724 - stemTop), transform: nil)
    let base = CGPath(roundedRect: CGRect(x: cx - 124, y: 706, width: 248, height: 58), cornerWidth: 29, cornerHeight: 29, transform: nil)
    // Sound arcs, centred on the head, one each side.
    let arcCentre = CGPoint(x: cx, y: 392), ar: CGFloat = 262, span: CGFloat = 0.62
    let arcs = CGMutablePath()
    let left = CGMutablePath(), right = CGMutablePath()
    left.addArc(center: arcCentre, radius: ar, startAngle: .pi - span, endAngle: .pi + span, clockwise: false)
    right.addArc(center: arcCentre, radius: ar, startAngle: -span, endAngle: span, clockwise: false)
    arcs.addPath(stroked(left, 50)); arcs.addPath(stroked(right, 50))
    // Scale the whole mark into the tile's central area (about 62% of the face wide) and centre it.
    let all = CGMutablePath()
    for part in [capsule, holder, stem, base, arcs] as [CGPath] { all.addPath(part) }
    let b = all.boundingBoxOfPath, k: CGFloat = 0.86
    var t = CGAffineTransform(translationX: 512, y: 512).scaledBy(x: k, y: k).translatedBy(x: -b.midX, y: -b.midY)
    func fit(_ p: CGPath) -> CGPath { p.copy(using: &t)! }
    return Mark(capsule: fit(capsule), capsuleShade: fit(shade), holder: fit(holder), stem: fit(stem), base: fit(base), arcs: fit(arcs))
}

/// Every part of the mark, as one outline (for the shadow and the menu bar).
func markOutline(_ m: Mark) -> CGPath {
    let p = CGMutablePath()
    for part in [m.capsule, m.holder, m.stem, m.base, m.arcs] { p.addPath(part) }
    return p
}

// ---------- palettes ----------
// tile: top-left and bottom-right of the face. rim: the edge, light to deep.
// glyph: light (head), mid (arcs), deep (holder and stand), shade (the head's far side).
struct Palette {
    let tileTop, tileBottom, rimTop, rimBottom: CGColor
    let light, lightEnd, mid, midEnd, deep, deepEnd: CGColor
    let shade: CGColor
    let glyphShadow: CGColor
}
let palettes: [String: Palette] = [
    "white": Palette(tileTop: rgb(0xFFFFFF), tileBottom: rgb(0xEEF1F8), rimTop: rgb(0x8DB2FF), rimBottom: rgb(0x2B3FE8),
                     light: rgb(0x6E9BFF), lightEnd: rgb(0x4774FF), mid: rgb(0x8CB0FF), midEnd: rgb(0x5C88FF),
                     deep: rgb(0x3554F2), deepEnd: rgb(0x2236E0), shade: rgb(0x1A2FD0, 0.22),
                     glyphShadow: rgb(0x1E2FB8, 0.28)),
    "cobalt": Palette(tileTop: rgb(0x6C8AFF), tileBottom: rgb(0x3445E0), rimTop: rgb(0xB9CCFF), rimBottom: rgb(0x1F2BB0),
                      light: rgb(0xFFFFFF), lightEnd: rgb(0xF1F4FF), mid: rgb(0xDDE6FF), midEnd: rgb(0xB9CBFF),
                      deep: rgb(0xEEF2FF), deepEnd: rgb(0xD4DEFF), shade: rgb(0x2B3FE8, 0.16),
                      glyphShadow: rgb(0x0B1378, 0.35)),
    "night": Palette(tileTop: rgb(0x2A2D35), tileBottom: rgb(0x111318), rimTop: rgb(0x6E9BFF), rimBottom: rgb(0x2236E0),
                     light: rgb(0x8CB0FF), lightEnd: rgb(0x5C88FF), mid: rgb(0xA9C4FF), midEnd: rgb(0x7A9EFF),
                     deep: rgb(0x4F74FF), deepEnd: rgb(0x3554F2), shade: rgb(0x0B1378, 0.25),
                     glyphShadow: rgb(0x000000, 0.45)),
]

func newContext(_ w: Int, _ h: Int) -> CGContext {
    CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: 0,
              space: sRGB, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
}

/// Fills `path` with a vertical gradient over `box`.
func fill(_ ctx: CGContext, _ path: CGPath, _ a: CGColor, _ b: CGColor, _ box: CGRect) {
    ctx.saveGState()
    ctx.addPath(path); ctx.clip()
    ctx.drawLinearGradient(gradient([a, b]), start: CGPoint(x: box.midX, y: box.minY), end: CGPoint(x: box.midX, y: box.maxY), options: [.drawsBeforeStartLocation, .drawsAfterEndLocation])
    ctx.restoreGState()
}

/// Draws the tile and mark in the 1024 space (the caller sets the transform).
func drawTile(_ ctx: CGContext, shadow: Bool, scale s: CGFloat) {
    let pal = palettes[paletteName]!
    let outer = squircle(CGRect(x: 100, y: 100, width: 824, height: 824), 185)
    // 1. Drop shadow under the whole tile (Apple's template: soft, slightly down).
    if shadow {
        ctx.saveGState()
        ctx.setShadow(offset: CGSize(width: 0, height: -10 * s), blur: 26 * s, color: rgb(0x000000, 0.30))
        ctx.addPath(outer); ctx.setFillColor(pal.tileBottom); ctx.fillPath()
        ctx.restoreGState()
    }
    // 2. Rim: the tile's edge in the brand blue, light at the top left, deep at the bottom right.
    let rimWidth: CGFloat = withRim ? 22 : 0
    ctx.saveGState()
    ctx.addPath(outer); ctx.clip()
    if withRim {
        ctx.drawLinearGradient(gradient([pal.rimTop, pal.rimBottom]), start: CGPoint(x: 160, y: 120), end: CGPoint(x: 864, y: 904), options: [])
    }
    // 3. Face, inset by the rim, with an inner shadow along its top edge so it sits in the rim.
    let face = squircle(CGRect(x: 100 + rimWidth, y: 100 + rimWidth, width: 824 - 2 * rimWidth, height: 824 - 2 * rimWidth), 185 - rimWidth)
    ctx.addPath(face); ctx.clip()
    ctx.drawLinearGradient(gradient([pal.tileTop, pal.tileBottom]), start: CGPoint(x: 220, y: 130), end: CGPoint(x: 804, y: 894), options: [])
    // Soft light from the top left.
    let light = gradient([rgb(0xFFFFFF, 0.55), rgb(0xFFFFFF, 0)])
    ctx.drawRadialGradient(light, startCenter: CGPoint(x: 300, y: 200), startRadius: 0, endCenter: CGPoint(x: 300, y: 200), endRadius: 560, options: [])
    // Inner edge: a thin dark line inside the face's top, and a lighter one at its bottom (a bevel).
    ctx.saveGState()
    let ring = CGMutablePath()
    ring.addRect(CGRect(x: 0, y: 0, width: 1024, height: 1024))
    ring.addPath(face)
    ctx.addPath(ring)
    ctx.setShadow(offset: CGSize(width: 0, height: -4 * s), blur: 14 * s, color: rgb(0x0A1440, withRim ? 0.22 : 0.10))
    ctx.setFillColor(rgb(0x000000))
    ctx.fillPath(using: .evenOdd)
    ctx.restoreGState()
    if !withRim {
        // Without a rim the face needs a crisp edge: a hairline, darker at the bottom.
        ctx.addPath(face); ctx.setLineWidth(5)
        ctx.replacePathWithStrokedPath(); ctx.clip()
        ctx.drawLinearGradient(gradient([rgb(0xFFFFFF, 0.9), rgb(0x9AA3B8, 0.55)]), start: CGPoint(x: 512, y: 100), end: CGPoint(x: 512, y: 924), options: [])
        ctx.resetClip(); ctx.addPath(face); ctx.clip()
    }

    // 4. The mark, with a soft blue shadow so it sits on the face.
    let m = makeMark()
    let all = markOutline(m), box = all.boundingBoxOfPath
    ctx.saveGState()
    ctx.setShadow(offset: CGSize(width: 0, height: -14 * s), blur: 30 * s, color: pal.glyphShadow)
    ctx.beginTransparencyLayer(auxiliaryInfo: nil)
    fill(ctx, m.arcs, pal.mid, pal.midEnd, box)
    fill(ctx, m.holder, pal.deep, pal.deepEnd, box)
    fill(ctx, m.stem, pal.deep, pal.deepEnd, box)
    fill(ctx, m.base, pal.deep, pal.deepEnd, box)
    fill(ctx, m.capsule, pal.light, pal.lightEnd, m.capsule.boundingBoxOfPath)
    // The head's far side, a shade deeper.
    ctx.saveGState()
    ctx.addPath(m.capsule); ctx.clip()
    ctx.addPath(m.capsuleShade); ctx.setFillColor(pal.shade); ctx.fillPath()
    // A highlight down the head's lit side.
    let hb = m.capsule.boundingBoxOfPath
    let hl = CGRect(x: hb.minX, y: hb.minY, width: hb.width * 0.42, height: hb.height)
    ctx.clip(to: hl)
    ctx.drawLinearGradient(gradient([rgb(0xFFFFFF, 0.0), rgb(0xFFFFFF, 0.16), rgb(0xFFFFFF, 0.0)], [0, 0.45, 1]),
                           start: CGPoint(x: hl.minX, y: hl.midY), end: CGPoint(x: hl.maxX, y: hl.midY), options: [])
    ctx.restoreGState()
    ctx.endTransparencyLayer()
    ctx.restoreGState()

    ctx.restoreGState()
}

func save(_ image: CGImage, _ name: String) {
    try! NSBitmapImageRep(cgImage: image).representation(using: .png, properties: [:])!.write(to: outDir.appendingPathComponent(name))
}

// App icon: the full macOS template, 1024 px.
do {
    let ctx = newContext(1024, 1024)
    ctx.translateBy(x: 0, y: 1024); ctx.scaleBy(x: 1, y: -1)
    drawTile(ctx, shadow: true, scale: 1)
    save(ctx.makeImage()!, fileName)
}
// Window logo: just the tile, no margin or shadow, 256 px.
do {
    let size: CGFloat = 256
    let ctx = newContext(Int(size), Int(size))
    ctx.translateBy(x: 0, y: size); ctx.scaleBy(x: size / 824, y: -size / 824); ctx.translateBy(x: -100, y: -100)
    drawTile(ctx, shadow: false, scale: size / 824)
    save(ctx.makeImage()!, "logo.png")
}
// Menu bar: the mark alone in black, 36 px (18 pt at 2x), used as a template image.
do {
    let size: CGFloat = 36
    let m = markOutline(makeMark()), box = m.boundingBoxOfPath
    let side = max(box.width, box.height) * 1.02
    let ctx = newContext(Int(size), Int(size))
    ctx.translateBy(x: 0, y: size); ctx.scaleBy(x: size / side, y: -size / side)
    ctx.translateBy(x: -(box.midX - side / 2), y: -(box.midY - side / 2))
    ctx.addPath(m); ctx.setFillColor(rgb(0x000000)); ctx.fillPath()
    save(ctx.makeImage()!, "tray.png")
}
print("ok \(fileName)")

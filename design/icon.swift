// Utter icon: a hand-drawn microphone speaking (head, holder, stem, base and a sound arc on
// each side) in blue ink on a white tile.
// Follows Apple's macOS template: 1024 canvas, 824 square with smoothed corners, 100 margin.
// Usage: icon <out-dir> <mark> <palette> [name]
//   marks: speak (Utter), echo, broadcast, waves, stand, stem, mic, u, wave, cursive.
// Writes the app icon ([name], default icon-<mark>-<palette>.png), logo.png for the window and tray.png for the menu bar.
import AppKit

let args = CommandLine.arguments
let outDir = URL(fileURLWithPath: args[1])
let markName = args[2], paletteName = args[3]
let fileName = args.count > 4 ? args[4] : "icon-\(markName)-\(paletteName).png"

func rgb(_ hex: UInt32, _ a: CGFloat = 1) -> CGColor {
    CGColor(srgbRed: CGFloat((hex >> 16) & 0xff) / 255, green: CGFloat((hex >> 8) & 0xff) / 255, blue: CGFloat(hex & 0xff) / 255, alpha: a)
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
    // One corner (top right, corner at origin, x leftwards negative, y down), as points.
    func cubic(_ p0: CGPoint, _ p1: CGPoint, _ p2: CGPoint, _ p3: CGPoint, _ n: Int) -> [CGPoint] {
        (1...n).map { i in
            let t = CGFloat(i) / CGFloat(n), u = 1 - t
            return CGPoint(x: u*u*u*p0.x + 3*u*u*t*p1.x + 3*u*t*t*p2.x + t*t*t*p3.x,
                           y: u*u*u*p0.y + 3*u*u*t*p1.y + 3*u*t*t*p2.y + t*t*t*p3.y)
        }
    }
    let s0 = CGPoint(x: -p, y: 0)
    let p3 = CGPoint(x: s0.x + a + b + c, y: d)
    var corner = [s0]
    corner += cubic(s0, CGPoint(x: s0.x + a, y: 0), CGPoint(x: s0.x + a + b, y: 0), p3, 40)
    let centre = CGPoint(x: -R, y: R)
    let q0 = CGPoint(x: p3.x + L, y: p3.y + L)
    let t1 = atan2(p3.y - centre.y, p3.x - centre.x), t2 = atan2(q0.y - centre.y, q0.x - centre.x)
    corner += (1...40).map { i in let t = t1 + (t2 - t1) * CGFloat(i) / 40; return CGPoint(x: centre.x + R * cos(t), y: centre.y + R * sin(t)) }
    corner += cubic(q0, CGPoint(x: q0.x + d, y: q0.y + c), CGPoint(x: q0.x + d, y: q0.y + b + c), CGPoint(x: 0, y: p), 40)
    // Place it at all four corners, going clockwise (y-down).
    let path = CGMutablePath()
    let corners: [(CGPoint, CGFloat, CGFloat, Bool)] = [
        (CGPoint(x: r0.maxX, y: r0.minY), 1, 1, false),   // top right
        (CGPoint(x: r0.maxX, y: r0.maxY), 1, -1, true),   // bottom right
        (CGPoint(x: r0.minX, y: r0.maxY), -1, -1, false), // bottom left
        (CGPoint(x: r0.minX, y: r0.minY), -1, 1, true),   // top left
    ]
    var first = true
    for (origin, sx, sy, swap) in corners {
        let pts = corner.map { q -> CGPoint in
            let v = swap ? CGPoint(x: -q.y * sx * -1 * (sx == sy ? 1 : 1), y: q.x) : q
            return v
        }
        _ = pts
        // Map: for each corner, rotate the top-right template by 0/90/180/270 degrees.
        let k: Int = (sx, sy) == (1, 1) ? 0 : (sx, sy) == (1, -1) ? 1 : (sx, sy) == (-1, -1) ? 2 : 3
        for q in corner {
            var v = q
            for _ in 0..<k { v = CGPoint(x: -v.y, y: v.x) }   // rotate 90 degrees clockwise in y-down
            let pt = CGPoint(x: origin.x + v.x, y: origin.y + v.y)
            if first { path.move(to: pt); first = false } else { path.addLine(to: pt) }
        }
    }
    path.closeSubpath()
    return path
}

// ---------- organic noise (deterministic) ----------
struct Noise {
    var phases: [CGFloat] = []
    init(seed: UInt64) {
        var s = seed
        for _ in 0..<16 { s = s &* 6364136223846793005 &+ 1442695040888963407; phases.append(CGFloat(s >> 33) / CGFloat(1 << 31) * 2 * .pi) }
    }
    /// Smooth wobble in about -1...1.
    func low(_ t: CGFloat) -> CGFloat {
        (0.55 * sin(2 * .pi * 2.3 * t + phases[0]) + 0.3 * sin(2 * .pi * 5.1 * t + phases[1]) + 0.15 * sin(2 * .pi * 9.7 * t + phases[2]))
    }
    /// Fine brush grain in about -1...1.
    func grain(_ t: CGFloat) -> CGFloat {
        (0.5 * sin(2 * .pi * 31 * t + phases[3]) + 0.3 * sin(2 * .pi * 57 * t + phases[4]) + 0.2 * sin(2 * .pi * 113 * t + phases[5]))
    }
}

// ---------- centre lines ----------
func catmullRom(_ pts: [CGPoint], steps: Int = 40) -> [CGPoint] {
    var out: [CGPoint] = []
    for i in 0..<(pts.count - 1) {
        let p0 = pts[max(i - 1, 0)], p1 = pts[i], p2 = pts[i + 1], p3 = pts[min(i + 2, pts.count - 1)]
        for s in 0..<steps {
            let t = CGFloat(s) / CGFloat(steps), t2 = t * t, t3 = t2 * t
            let x = 0.5 * ((2 * p1.x) + (-p0.x + p2.x) * t + (2 * p0.x - 5 * p1.x + 4 * p2.x - p3.x) * t2 + (-p0.x + 3 * p1.x - 3 * p2.x + p3.x) * t3)
            let y = 0.5 * ((2 * p1.y) + (-p0.y + p2.y) * t + (2 * p0.y - 5 * p1.y + 4 * p2.y - p3.y) * t2 + (-p0.y + 3 * p1.y - 3 * p2.y + p3.y) * t3)
            out.append(CGPoint(x: x, y: y))
        }
    }
    out.append(pts.last!)
    return out
}

func resample(_ pts: [CGPoint], count: Int) -> [CGPoint] {
    var lengths: [CGFloat] = [0]
    for i in 1..<pts.count { lengths.append(lengths[i - 1] + hypot(pts[i].x - pts[i - 1].x, pts[i].y - pts[i - 1].y)) }
    let total = lengths.last!
    var out: [CGPoint] = []
    var j = 1
    for k in 0..<count {
        let target = total * CGFloat(k) / CGFloat(count - 1)
        while j < pts.count - 1 && lengths[j] < target { j += 1 }
        let span = max(lengths[j] - lengths[j - 1], 0.0001)
        let u = (target - lengths[j - 1]) / span
        out.append(CGPoint(x: pts[j - 1].x + (pts[j].x - pts[j - 1].x) * u, y: pts[j - 1].y + (pts[j].y - pts[j - 1].y) * u))
    }
    return out
}

func smoothstep(_ a: CGFloat, _ b: CGFloat, _ x: CGFloat) -> CGFloat {
    let t = min(max((x - a) / (b - a), 0), 1); return t * t * (3 - 2 * t)
}

/// An ink stroke along `line`: pressed at the start, lifting (thinner) at the end, uneven edges.
func brushStroke(_ line: [CGPoint], width W: CGFloat, seed: UInt64, lift: CGFloat = 0.45, press pressStart: CGFloat = 0.82) -> CGPath {
    let pts = resample(line, count: 700)
    var total: CGFloat = 0
    for i in 1..<pts.count { total += hypot(pts[i].x - pts[i - 1].x, pts[i].y - pts[i - 1].y) }
    let n = Noise(seed: seed), nl = Noise(seed: seed &+ 11), nr = Noise(seed: seed &+ 23)
    var left: [CGPoint] = [], right: [CGPoint] = []
    var widths: [CGFloat] = []
    for i in 0..<pts.count {
        let t = CGFloat(i) / CGFloat(pts.count - 1)
        let a = pts[max(i - 1, 0)], b = pts[min(i + 1, pts.count - 1)]
        let len = max(hypot(b.x - a.x, b.y - a.y), 0.0001)
        let nx = -(b.y - a.y) / len, ny = (b.x - a.x) / len
        let press = pressStart + (1 - pressStart) * smoothstep(0, 0.08, t)
        let release = 1 - lift * smoothstep(0.78, 1, t)
        let u = t * total / 700          // distance along the stroke, in 700 px units
        let w = W * press * release * (1 + 0.06 * n.low(u))
        widths.append(w)
        let wl = w / 2 * (1 + 0.04 * nl.low(u * 2) + 0.014 * nl.grain(u))
        let wr = w / 2 * (1 + 0.04 * nr.low(u * 2) + 0.014 * nr.grain(u))
        left.append(CGPoint(x: pts[i].x + nx * wl, y: pts[i].y + ny * wl))
        right.append(CGPoint(x: pts[i].x - nx * wr, y: pts[i].y - ny * wr))
    }
    let path = CGMutablePath()
    path.move(to: left[0])
    for p in left.dropFirst() { path.addLine(to: p) }
    // End cap: a slightly flattened round.
    func cap(_ center: CGPoint, _ from: CGPoint, _ radius: CGFloat, _ dir: CGFloat) {
        let start = atan2(from.y - center.y, from.x - center.x)
        for k in 1...24 {
            let ang = start + dir * .pi * CGFloat(k) / 24
            let r = radius * (1 - 0.12 * sin(.pi * CGFloat(k) / 24))
            path.addLine(to: CGPoint(x: center.x + cos(ang) * r, y: center.y + sin(ang) * r))
        }
    }
    cap(pts.last!, left.last!, widths.last! / 2, -1)
    for p in right.reversed().dropFirst() { path.addLine(to: p) }
    cap(pts[0], right[0], widths[0] / 2, -1)
    path.closeSubpath()
    return path
}

/// A dab of ink: a slightly irregular round.
func blob(_ c: CGPoint, _ r: CGFloat, seed: UInt64) -> CGPath {
    let n = Noise(seed: seed)
    let p = CGMutablePath()
    for k in 0...180 {
        let t = CGFloat(k) / 180, ang = t * 2 * .pi
        let rr = r * (1 + 0.05 * n.low(t) + 0.012 * n.grain(t))
        let pt = CGPoint(x: c.x + cos(ang) * rr, y: c.y + sin(ang) * rr)
        k == 0 ? p.move(to: pt) : p.addLine(to: pt)
    }
    p.closeSubpath()
    return p
}

// ---------- marks (y-down, 1024 space, centred on 512) ----------
func markU() -> CGPath {
    // A brushed U, written in one stroke, with a dab of ink for the voice.
    let line = catmullRom([
        CGPoint(x: 372, y: 372), CGPoint(x: 370, y: 430), CGPoint(x: 374, y: 520), CGPoint(x: 400, y: 590),
        CGPoint(x: 452, y: 638), CGPoint(x: 516, y: 652), CGPoint(x: 580, y: 636), CGPoint(x: 626, y: 588),
        CGPoint(x: 648, y: 516), CGPoint(x: 654, y: 430), CGPoint(x: 656, y: 360),
    ])
    let p = CGMutablePath()
    p.addPath(brushStroke(line, width: 74, seed: 7))
    p.addPath(blob(CGPoint(x: 513, y: 452), 44, seed: 3))
    return p
}

func markMic() -> CGPath {
    // The mic held by a U, drawn with a brush: one stroke for the U, one for the mic.
    let u = catmullRom([
        CGPoint(x: 380, y: 448), CGPoint(x: 381, y: 500), CGPoint(x: 392, y: 566), CGPoint(x: 424, y: 616),
        CGPoint(x: 470, y: 646), CGPoint(x: 516, y: 654), CGPoint(x: 564, y: 644), CGPoint(x: 608, y: 612),
        CGPoint(x: 636, y: 562), CGPoint(x: 646, y: 500), CGPoint(x: 648, y: 440),
    ])
    let mic = catmullRom([CGPoint(x: 510, y: 356), CGPoint(x: 512, y: 430), CGPoint(x: 514, y: 508)])
    let p = CGMutablePath()
    p.addPath(brushStroke(u, width: 62, seed: 7, lift: 0.4))
    p.addPath(brushStroke(mic, width: 96, seed: 31, lift: 0.12))
    return p
}

/// The U and mic of markMic, re-centred so the mark can grow a stand below it.
func micParts() -> [CGPath] {
    let u = catmullRom([
        CGPoint(x: 392, y: 430), CGPoint(x: 393, y: 480), CGPoint(x: 402, y: 540), CGPoint(x: 430, y: 588),
        CGPoint(x: 470, y: 616), CGPoint(x: 514, y: 624), CGPoint(x: 558, y: 614), CGPoint(x: 598, y: 586),
        CGPoint(x: 624, y: 538), CGPoint(x: 634, y: 480), CGPoint(x: 636, y: 424),
    ])
    let mic = catmullRom([CGPoint(x: 510, y: 338), CGPoint(x: 512, y: 410), CGPoint(x: 514, y: 484)])
    return [brushStroke(u, width: 58, seed: 7, lift: 0.4), brushStroke(mic, width: 92, seed: 31, lift: 0.1, press: 0.96)]
}

func markStand() -> CGPath {
    // A microphone anyone recognises: head, holder, stem and base, each one brush stroke.
    let p = CGMutablePath()
    for part in micParts() { p.addPath(part) }
    let stem = catmullRom([CGPoint(x: 514, y: 628), CGPoint(x: 513, y: 666), CGPoint(x: 514, y: 700)])
    let base = catmullRom([CGPoint(x: 452, y: 712), CGPoint(x: 514, y: 709), CGPoint(x: 578, y: 711)])
    p.addPath(brushStroke(stem, width: 46, seed: 41, lift: 0.0, press: 1))
    p.addPath(brushStroke(base, width: 44, seed: 53, lift: 0.3, press: 0.92))
    return p
}

func markStem() -> CGPath {
    // Head, holder and a short stem: the mic, still very little.
    let p = CGMutablePath()
    for part in micParts() { p.addPath(part) }
    let stem = catmullRom([CGPoint(x: 514, y: 628), CGPoint(x: 513, y: 670), CGPoint(x: 515, y: 714)])
    p.addPath(brushStroke(stem, width: 52, seed: 41, lift: 0.3))
    return p
}

func markWaves() -> CGPath {
    // The mic, speaking: one sound arc on each side.
    let p = CGMutablePath()
    for part in micParts() { p.addPath(part) }
    let left = catmullRom([CGPoint(x: 322, y: 392), CGPoint(x: 300, y: 450), CGPoint(x: 304, y: 512), CGPoint(x: 330, y: 566)])
    let right = catmullRom([CGPoint(x: 706, y: 392), CGPoint(x: 728, y: 450), CGPoint(x: 724, y: 512), CGPoint(x: 698, y: 566)])
    p.addPath(brushStroke(left, width: 40, seed: 61, lift: 0.5))
    p.addPath(brushStroke(right, width: 40, seed: 67, lift: 0.5))
    return p
}

func addStand(_ p: CGMutablePath) {
    let stem = catmullRom([CGPoint(x: 514, y: 628), CGPoint(x: 513, y: 666), CGPoint(x: 514, y: 700)])
    let base = catmullRom([CGPoint(x: 452, y: 712), CGPoint(x: 514, y: 709), CGPoint(x: 578, y: 711)])
    p.addPath(brushStroke(stem, width: 46, seed: 41, lift: 0.0, press: 1))
    p.addPath(brushStroke(base, width: 44, seed: 53, lift: 0.3, press: 0.92))
}

/// Sound arcs on both sides of the mic: the pair from markWaves, and optionally a
/// larger, thinner pair around them (same centre, so they read as one voice).
func addWaves(_ p: CGMutablePath, outer: Bool) {
    let left = [CGPoint(x: 322, y: 392), CGPoint(x: 300, y: 450), CGPoint(x: 304, y: 512), CGPoint(x: 330, y: 566)]
    let far = [CGPoint(x: 284, y: 352), CGPoint(x: 248, y: 412), CGPoint(x: 239, y: 482), CGPoint(x: 250, y: 548), CGPoint(x: 286, y: 606)]
    let mirror = { (pts: [CGPoint]) in pts.map { CGPoint(x: 1028 - $0.x, y: $0.y) } }
    p.addPath(brushStroke(catmullRom(left), width: 40, seed: 61, lift: 0.5))
    p.addPath(brushStroke(catmullRom(mirror(left)), width: 40, seed: 67, lift: 0.5))
    if outer {
        p.addPath(brushStroke(catmullRom(far), width: 32, seed: 71, lift: 0.55))
        p.addPath(brushStroke(catmullRom(mirror(far)), width: 32, seed: 73, lift: 0.55))
    }
}

func markSpeak() -> CGPath {
    // The waves mic on its stand: head, holder, stem, base, and its voice on both sides.
    let p = CGMutablePath()
    for part in micParts() { p.addPath(part) }
    addStand(p)
    addWaves(p, outer: false)
    return p
}

func markEcho() -> CGPath {
    // The waves mic with its voice carrying further: two arcs on each side.
    let p = CGMutablePath()
    for part in micParts() { p.addPath(part) }
    addWaves(p, outer: true)
    return p
}

func markBroadcast() -> CGPath {
    // Stand and two arcs a side: the fullest version.
    let p = CGMutablePath()
    for part in micParts() { p.addPath(part) }
    addStand(p)
    addWaves(p, outer: true)
    return p
}

func markWave() -> CGPath {
    // A voice, drawn: a single line that swells in the middle.
    var pts: [CGPoint] = []
    for i in 0...240 {
        let t = CGFloat(i) / 240
        let x = 300 + 424 * t
        let env = pow(sin(.pi * t), 1.4)
        let y = 512 - 150 * env * sin(2 * .pi * 2.0 * t + 0.25)
        pts.append(CGPoint(x: x, y: y))
    }
    return brushStroke(pts, width: 58, seed: 19, lift: 0.5)
}

func markCursive() -> CGPath {
    // A handwritten "u": in, down, round, up, down, and out.
    let line = catmullRom([
        CGPoint(x: 292, y: 520), CGPoint(x: 330, y: 470), CGPoint(x: 378, y: 408), CGPoint(x: 392, y: 470),
        CGPoint(x: 398, y: 560), CGPoint(x: 438, y: 624), CGPoint(x: 506, y: 628), CGPoint(x: 572, y: 560),
        CGPoint(x: 610, y: 420), CGPoint(x: 612, y: 520), CGPoint(x: 640, y: 614), CGPoint(x: 694, y: 620),
        CGPoint(x: 734, y: 572),
    ])
    return brushStroke(line, width: 62, seed: 5, lift: 0.55)
}

// ---------- palettes: tile top-left, tile bottom-right, ink ----------
struct Palette { let tileTop: CGColor, tileBottom: CGColor, inkTop: CGColor, inkBottom: CGColor, grain: CGFloat }
let palettes: [String: Palette] = [
    "white": Palette(tileTop: rgb(0xFFFFFF), tileBottom: rgb(0xECEFF6), inkTop: rgb(0x4F86FF), inkBottom: rgb(0x2438E8), grain: 0.5),
    "cobalt": Palette(tileTop: rgb(0x6C8AFF), tileBottom: rgb(0x3445E0), inkTop: rgb(0xFFF7E8), inkBottom: rgb(0xFFF1DC), grain: 1),
    "paper": Palette(tileTop: rgb(0xFBF6EC), tileBottom: rgb(0xEFE5D3), inkTop: rgb(0x2C3CE6), inkBottom: rgb(0x2333D9), grain: 1),
    "tangerine": Palette(tileTop: rgb(0xFF9A4D), tileBottom: rgb(0xFF6A3D), inkTop: rgb(0x1E1A17), inkBottom: rgb(0x1E1A17), grain: 1),
    "lilac": Palette(tileTop: rgb(0xC9B8FF), tileBottom: rgb(0xA894FF), inkTop: rgb(0x1E1838), inkBottom: rgb(0x1E1838), grain: 1),
    "night": Palette(tileTop: rgb(0x23252B), tileBottom: rgb(0x111215), inkTop: rgb(0xFFF4E2), inkBottom: rgb(0xFFF4E2), grain: 1),
]

/// The mark, 10% larger than drawn, centred in the tile.
func mark() -> CGPath {
    let marks: [String: (CGPath, CGFloat, CGFloat)] = [   // drawing, height and widest width it is scaled to
        "mic": (markMic(), 362, 999), "stand": (markStand(), 404, 999), "stem": (markStem(), 404, 999),
        "waves": (markWaves(), 330, 999), "speak": (markSpeak(), 400, 470), "echo": (markEcho(), 330, 480),
        "broadcast": (markBroadcast(), 400, 480),
        "u": (markU(), 330, 999), "wave": (markWave(), 300, 999), "cursive": (markCursive(), 250, 999),
    ]
    let (m, height, width) = marks[markName]!
    let box = m.boundingBoxOfPath
    let k = min(height / box.height, width / box.width)
    var t = CGAffineTransform(translationX: 512, y: 512).scaledBy(x: k, y: k).translatedBy(x: -box.midX, y: -box.midY)
    return m.copy(using: &t)!
}

func newContext(_ w: Int, _ h: Int) -> CGContext {
    CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: 0,
              space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
}

/// Draws the tile and mark in the 1024 space (the caller sets the transform).
func drawTile(_ ctx: CGContext, shadow: Bool, scale s: CGFloat) {
    let pal = palettes[paletteName]!
    let top = pal.tileTop, bottom = pal.tileBottom
    let body = squircle(CGRect(x: 100, y: 100, width: 824, height: 824), 185)
    if shadow {
        ctx.saveGState()
        ctx.setShadow(offset: CGSize(width: 0, height: -8 * s), blur: 22 * s, color: rgb(0x000000, 0.28))
        ctx.addPath(body); ctx.setFillColor(bottom); ctx.fillPath()
        ctx.restoreGState()
    }
    ctx.saveGState()
    ctx.addPath(body); ctx.clip()
    let g = CGGradient(colorsSpace: CGColorSpace(name: CGColorSpace.sRGB), colors: [top, bottom] as CFArray, locations: [0, 1])!
    ctx.drawLinearGradient(g, start: CGPoint(x: 200, y: 120), end: CGPoint(x: 824, y: 904), options: [])
    let light = CGGradient(colorsSpace: CGColorSpace(name: CGColorSpace.sRGB), colors: [rgb(0xFFFFFF, 0.18), rgb(0xFFFFFF, 0)] as CFArray, locations: [0, 1])!
    ctx.drawRadialGradient(light, startCenter: CGPoint(x: 280, y: 180), startRadius: 0, endCenter: CGPoint(x: 280, y: 180), endRadius: 620, options: [])
    // Paper grain: tiny specks, barely there.
    var seed: UInt64 = 42
    for _ in 0..<9000 {
        seed = seed &* 6364136223846793005 &+ 1442695040888963407
        let x = CGFloat((seed >> 20) % 824) + 100, y = CGFloat((seed >> 40) % 824) + 100
        ctx.setFillColor((seed >> 10) & 1 == 0 ? rgb(0x000000, 0.035 * pal.grain) : rgb(0xFFFFFF, 0.05 * pal.grain))
        ctx.fill(CGRect(x: x, y: y, width: 1.6, height: 1.6))
    }
    let m = mark(), box = m.boundingBoxOfPath
    ctx.addPath(m); ctx.clip()
    let ink = CGGradient(colorsSpace: CGColorSpace(name: CGColorSpace.sRGB), colors: [pal.inkTop, pal.inkBottom] as CFArray, locations: [0, 1])!
    ctx.drawLinearGradient(ink, start: CGPoint(x: box.midX, y: box.minY), end: CGPoint(x: box.midX, y: box.maxY), options: [])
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
    let m = mark(), box = m.boundingBoxOfPath
    let side = max(box.width, box.height) * 1.02
    let ctx = newContext(Int(size), Int(size))
    ctx.translateBy(x: 0, y: size); ctx.scaleBy(x: size / side, y: -size / side)
    ctx.translateBy(x: -(box.midX - side / 2), y: -(box.midY - side / 2))
    ctx.addPath(m); ctx.setFillColor(rgb(0x000000)); ctx.fillPath()
    save(ctx.makeImage()!, "tray.png")
}
print("ok \(fileName)")

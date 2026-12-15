// Draws the DMG installer window's background: light (Finder's icon labels
// are black in light mode, so a dark background hides them), a soft arrow from
// Utter to Applications, and one line of instructions.
// Run: swift design/dmg-background.swift  (writes src-tauri/icons/dmg-background.png)
import AppKit

let size = NSSize(width: 660, height: 400)
let scale: CGFloat = 2
let rep = NSBitmapImageRep(
    bitmapDataPlanes: nil, pixelsWide: Int(size.width * scale), pixelsHigh: Int(size.height * scale),
    bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false,
    colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
rep.size = size
NSGraphicsContext.saveGraphicsState()
NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)

// Background: soft light grey with a faint cobalt glow at the top, like the app icon.
NSGradient(colors: [NSColor(red: 0.965, green: 0.97, blue: 0.985, alpha: 1),
                    NSColor(red: 0.925, green: 0.935, blue: 0.955, alpha: 1)])!
    .draw(in: NSRect(origin: .zero, size: size), angle: -90)
let glow = NSGradient(colors: [NSColor(red: 0.30, green: 0.45, blue: 1, alpha: 0.14), .clear])!
glow.draw(fromCenter: NSPoint(x: 330, y: 420), radius: 0, toCenter: NSPoint(x: 330, y: 420), radius: 340, options: [])

// Title and hint (y is from the bottom).
func text(_ s: String, _ y: CGFloat, _ font: NSFont, _ color: NSColor) {
    let style = NSMutableParagraphStyle(); style.alignment = .center
    let a: [NSAttributedString.Key: Any] = [.font: font, .foregroundColor: color, .paragraphStyle: style]
    NSString(string: s).draw(in: NSRect(x: 0, y: y, width: size.width, height: 30), withAttributes: a)
}
text("Drag Utter into Applications", 330, .systemFont(ofSize: 19, weight: .semibold), NSColor(white: 0.1, alpha: 1))
text("Then open it from Applications. Free, and nothing you say leaves your Mac.", 306,
     .systemFont(ofSize: 12.5, weight: .regular), NSColor(white: 0, alpha: 0.5))

// Arrow between the two icons (icons sit centred at x 180 and 480, y 190 from the top).
let y: CGFloat = 400 - 190
let path = NSBezierPath()
path.move(to: NSPoint(x: 262, y: y))
path.line(to: NSPoint(x: 390, y: y))
path.lineWidth = 3
path.lineCapStyle = .round
NSColor(white: 0, alpha: 0.25).setStroke()
path.stroke()
let head = NSBezierPath()
head.move(to: NSPoint(x: 378, y: y + 11))
head.line(to: NSPoint(x: 392, y: y))
head.line(to: NSPoint(x: 378, y: y - 11))
head.lineWidth = 3
head.lineCapStyle = .round
head.lineJoinStyle = .round
head.stroke()

NSGraphicsContext.restoreGraphicsState()
let out = URL(fileURLWithPath: "src-tauri/icons/dmg-background.png")
try! rep.representation(using: .png, properties: [:])!.write(to: out)
print("wrote \(out.path)")

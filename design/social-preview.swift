// The card shown when the GitHub link is shared (1280×640): icon, name,
// one line on what Utter is, and a slice of the Home screenshot.
// Run: swift design/social-preview.swift  (writes design/social-preview.png)
import AppKit

let size = NSSize(width: 1280, height: 640)
let rep = NSBitmapImageRep(
    bitmapDataPlanes: nil, pixelsWide: Int(size.width), pixelsHigh: Int(size.height),
    bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false,
    colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
NSGraphicsContext.saveGraphicsState()
NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)

NSGradient(colors: [NSColor(red: 0.07, green: 0.075, blue: 0.10, alpha: 1),
                    NSColor(red: 0.035, green: 0.035, blue: 0.04, alpha: 1)])!
    .draw(in: NSRect(origin: .zero, size: size), angle: -90)
NSGradient(colors: [NSColor(red: 0.27, green: 0.42, blue: 1, alpha: 0.25), .clear])!
    .draw(fromCenter: NSPoint(x: 260, y: 520), radius: 0, toCenter: NSPoint(x: 260, y: 520), radius: 520, options: [])

// The Home screenshot, tilted out of the right edge.
if let shot = NSImage(contentsOfFile: "docs/home.png") {
    let w: CGFloat = 760, h = w * shot.size.height / shot.size.width
    let frame = NSRect(x: 610, y: 640 - 70 - h, width: w, height: h)
    NSGraphicsContext.saveGraphicsState()
    let clip = NSBezierPath(roundedRect: frame, xRadius: 18, yRadius: 18)
    let shadow = NSShadow(); shadow.shadowBlurRadius = 40; shadow.shadowColor = NSColor(white: 0, alpha: 0.6)
    shadow.set()
    NSColor.black.setFill(); clip.fill()
    clip.addClip()
    shot.draw(in: frame)
    NSGraphicsContext.restoreGraphicsState()
}

if let icon = NSImage(contentsOfFile: "design/icon-1024.png") {
    icon.draw(in: NSRect(x: 76, y: 400, width: 128, height: 128))
}
func text(_ s: String, _ x: CGFloat, _ y: CGFloat, _ w: CGFloat, _ h: CGFloat, _ font: NSFont, _ color: NSColor) {
    let style = NSMutableParagraphStyle(); style.lineSpacing = 6
    NSString(string: s).draw(in: NSRect(x: x, y: y, width: w, height: h),
                             withAttributes: [.font: font, .foregroundColor: color, .paragraphStyle: style])
}
text("Utter", 80, 290, 500, 100, .systemFont(ofSize: 76, weight: .bold), .white)
text("Free, private voice typing for the Mac.\nEnglish and 22 Indian languages.", 80, 180, 520, 90,
     .systemFont(ofSize: 30, weight: .medium), NSColor(white: 1, alpha: 0.72))
text("Hold fn, talk, let go.  Works offline.", 80, 120, 520, 34,
     .systemFont(ofSize: 22, weight: .regular), NSColor(white: 1, alpha: 0.45))

NSGraphicsContext.restoreGraphicsState()
try! rep.representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: "design/social-preview.png"))
print("wrote design/social-preview.png")

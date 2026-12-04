// Talking to macOS: is a text box focused, pasting, and the two sounds.

import AppKit
import AVFoundation

enum Focus {
    /// Electron/Chromium apps only expose their text boxes once asked to.
    static func enableAccessibility(for pid: pid_t) {
        let app = AXUIElementCreateApplication(pid)
        AXUIElementSetAttributeValue(app, "AXManualAccessibility" as CFString, kCFBooleanTrue)
    }

    /// Why the last `editableFocus()` answered the way it did, for the log.
    static var lastReason = ""

    /// true: a text box has focus. false: we're sure nothing editable does.
    /// nil: can't tell; the caller should paste anyway.
    static func editableFocus() -> Bool? {
        let app = NSWorkspace.shared.frontmostApplication
        let name = app?.bundleIdentifier ?? "unknown app"
        // Chromium and Electron apps (Chrome, Slack, VS Code, Claude...) build
        // their accessibility tree lazily, so "nothing focused" there often
        // just means "not ready yet".
        let lazy = isChromium(app)

        let system = AXUIElementCreateSystemWide()
        var value: CFTypeRef?
        let error = AXUIElementCopyAttributeValue(system, kAXFocusedUIElementAttribute as CFString, &value)
        guard error == .success, let value, CFGetTypeID(value) == AXUIElementGetTypeID() else {
            lastReason = "\(name): no focused element (AX \(error.rawValue))"
            return error == .noValue && !lazy ? false : nil
        }
        let element = value as! AXUIElement

        let role = stringAttribute(element, kAXRoleAttribute) ?? "no role"
        lastReason = "\(name): \(role)"
        if ["AXTextField", "AXTextArea", "AXComboBox", "AXSearchField"].contains(role) { return true }
        if boolAttribute(element, "AXEditable") == true { return true }

        var settable: DarwinBoolean = false
        if AXUIElementIsAttributeSettable(element, kAXSelectedTextRangeAttribute as CFString, &settable) == .success,
           settable.boolValue {
            return true
        }
        if lazy || ["AXWebArea", "AXGroup", "AXUnknown", "no role"].contains(role) { return nil }
        return false
    }

    /// Chromium-based apps ship a "<Name> Framework.framework" (Electron
    /// apps an "Electron Framework.framework").
    private static func isChromium(_ app: NSRunningApplication?) -> Bool {
        guard let frameworks = app?.bundleURL?.appendingPathComponent("Contents/Frameworks").path,
              let items = try? FileManager.default.contentsOfDirectory(atPath: frameworks) else { return false }
        return items.contains { $0.hasSuffix(" Framework.framework") }
    }

    private static func focusedElement() -> AXUIElement? {
        var value: CFTypeRef?
        let system = AXUIElementCreateSystemWide()
        guard AXUIElementCopyAttributeValue(system, kAXFocusedUIElementAttribute as CFString, &value) == .success,
              let value, CFGetTypeID(value) == AXUIElementGetTypeID() else { return nil }
        return (value as! AXUIElement)
    }

    /// The character just before the text cursor, if the app will say.
    static func characterBeforeCursor() -> Character? {
        guard let element = focusedElement() else { return nil }
        var rangeValue: CFTypeRef?
        guard AXUIElementCopyAttributeValue(element, kAXSelectedTextRangeAttribute as CFString, &rangeValue) == .success,
              let rangeValue, CFGetTypeID(rangeValue) == AXValueGetTypeID() else { return nil }
        var range = CFRange()
        guard AXValueGetValue(rangeValue as! AXValue, .cfRange, &range), range.location > 0 else { return nil }

        var before = CFRange(location: range.location - 1, length: 1)
        if let param = AXValueCreate(.cfRange, &before) {
            var out: CFTypeRef?
            if AXUIElementCopyParameterizedAttributeValue(
                element, kAXStringForRangeParameterizedAttribute as CFString, param, &out) == .success,
               let string = out as? String, let last = string.last {
                return last
            }
        }
        guard let whole = stringAttribute(element, kAXValueAttribute) else { return nil }
        let ns = whole as NSString
        guard range.location <= ns.length else { return nil }
        return ns.substring(with: NSRange(location: range.location - 1, length: 1)).last
    }

    /// Adds a leading space when the text would otherwise be glued to the
    /// word before the cursor ("numbers.Let's" -> "numbers. Let's").
    static func spaced(_ text: String) -> String {
        guard let first = text.first, first.isLetter || first.isNumber || "\"“‘(".contains(first),
              let previous = characterBeforeCursor(),
              !previous.isWhitespace, !"([{\"'“‘/-–—".contains(previous) else { return text }
        return " " + text
    }

    private static func stringAttribute(_ element: AXUIElement, _ name: String) -> String? {
        var value: CFTypeRef?
        guard AXUIElementCopyAttributeValue(element, name as CFString, &value) == .success else { return nil }
        return value as? String
    }

    private static func boolAttribute(_ element: AXUIElement, _ name: String) -> Bool? {
        var value: CFTypeRef?
        guard AXUIElementCopyAttributeValue(element, name as CFString, &value) == .success else { return nil }
        return (value as? NSNumber)?.boolValue
    }
}

enum Paster {
    /// Paste via the clipboard, then put back everything that was there
    /// before (text, images, files), unless something else copied meanwhile.
    static func paste(_ text: String) {
        let pasteboard = NSPasteboard.general
        let saved: [NSPasteboardItem] = (pasteboard.pasteboardItems ?? []).map { item in
            let copy = NSPasteboardItem()
            for type in item.types {
                if let data = item.data(forType: type) { copy.setData(data, forType: type) }
            }
            return copy
        }

        pasteboard.clearContents()
        pasteboard.setString(text, forType: .string)
        // Ask clipboard managers not to record this temporary entry.
        pasteboard.setData(Data(), forType: NSPasteboard.PasteboardType("org.nspasteboard.TransientType"))
        let ours = pasteboard.changeCount

        pressCommandV()

        DispatchQueue.main.asyncAfter(deadline: .now() + 0.6) {
            guard pasteboard.changeCount == ours else { return }
            pasteboard.clearContents()
            if !saved.isEmpty { pasteboard.writeObjects(saved) }
        }
    }

    private static func pressCommandV() {
        let source = CGEventSource(stateID: .combinedSessionState)
        for down in [true, false] {
            guard let event = CGEvent(keyboardEventSource: source, virtualKey: 9, keyDown: down) else { continue }
            event.flags = .maskCommand
            event.setIntegerValueField(.eventSourceUserData, value: KeyTap.marker)
            event.post(tap: .cgSessionEventTap)
        }
    }
}

final class Sounds {
    static let shared = Sounds()
    enum Kind { case start, stop }
    private var players: [Kind: AVAudioPlayer] = [:]

    private init() {
        players[.start] = try? AVAudioPlayer(data: Sounds.chirp(from: 620, to: 930))
        players[.stop] = try? AVAudioPlayer(data: Sounds.chirp(from: 900, to: 600))
        players.values.forEach { $0.volume = 0.4; $0.prepareToPlay() }
    }

    func play(_ kind: Kind) {
        let enabled = UserDefaults.standard.object(forKey: "utter.sounds") as? Bool ?? true
        guard enabled, let player = players[kind] else { return }
        player.currentTime = 0
        player.play()
    }

    /// A soft sine "tick" that glides between two pitches, as a WAV file.
    private static func chirp(from f0: Double, to f1: Double) -> Data {
        let rate = 44_100.0
        let duration = 0.17
        let count = Int(rate * duration)
        var samples = [Int16](repeating: 0, count: count)
        var phase = 0.0
        for i in 0..<count {
            let t = Double(i) / rate
            let glide = min(1, t / 0.08)
            let freq = f0 * pow(f1 / f0, glide)
            phase += 2 * .pi * freq / rate
            let attack = min(1, t / 0.012)
            let decay = exp(-max(0, t - 0.012) * 28)
            samples[i] = Int16(sin(phase) * attack * decay * 0.28 * Double(Int16.max))
        }
        var data = Data()
        func append<T>(_ value: T) { withUnsafeBytes(of: value) { data.append(contentsOf: $0) } }
        let bytes = UInt32(count * 2)
        data.append(contentsOf: Array("RIFF".utf8)); append(UInt32(36 + bytes).littleEndian)
        data.append(contentsOf: Array("WAVEfmt ".utf8)); append(UInt32(16).littleEndian)
        append(UInt16(1).littleEndian); append(UInt16(1).littleEndian)
        append(UInt32(rate).littleEndian); append(UInt32(rate * 2).littleEndian)
        append(UInt16(2).littleEndian); append(UInt16(16).littleEndian)
        data.append(contentsOf: Array("data".utf8)); append(bytes.littleEndian)
        samples.forEach { append($0.littleEndian) }
        return data
    }
}

// Talking to macOS: is a text box focused, pasting, and the two sounds.

import AppKit
import AVFoundation

enum Focus {
    /// Electron/Chromium apps only expose their text boxes once asked to.
    /// Electron listens for AXManualAccessibility; Chrome and the other
    /// Chromium browsers for AXEnhancedUserInterface. That one is only sent to
    /// browsers: some native apps animate their windows oddly with it on.
    static func enableAccessibility(for pid: pid_t) {
        let app = AXUIElementCreateApplication(pid)
        AXUIElementSetAttributeValue(app, "AXManualAccessibility" as CFString, kCFBooleanTrue)
        if let running = NSRunningApplication(processIdentifier: pid), isBrowser(running) {
            AXUIElementSetAttributeValue(app, "AXEnhancedUserInterface" as CFString, kCFBooleanTrue)
        }
    }

    /// Why the last `editableFocus()` answered the way it did, for the log.
    static var lastReason = ""

    private static let browserIDs: [String] = [
        "com.google.Chrome", "com.brave.Browser", "com.microsoft.edgemac", "company.thebrowser.",
        "org.chromium.", "com.vivaldi.", "com.operasoftware.", "com.apple.Safari", "org.mozilla.",
        "app.zen-browser.", "com.openai.atlas", "ai.perplexity.comet", "com.kagi.kagimacOS",
    ]

    static func isBrowser(_ app: NSRunningApplication) -> Bool {
        guard let id = app.bundleIdentifier else { return false }
        return browserIDs.contains { id.hasPrefix($0) }
    }

    /// A browser, or an app built on web pages (Electron, Chromium Embedded).
    /// Their pages often don't say which box has focus, especially the first
    /// time they're asked, so a vague answer from them isn't a "no".
    static func showsWebPages(_ app: NSRunningApplication?) -> Bool {
        guard let app else { return false }
        if isBrowser(app) { return true }
        guard let frameworks = app.bundleURL?.appendingPathComponent("Contents/Frameworks"),
              let names = try? FileManager.default.contentsOfDirectory(atPath: frameworks.path) else { return false }
        return names.contains { $0.hasPrefix("Electron") || $0.contains("Chromium") || $0.hasSuffix("Framework.framework") && $0.contains("Chrome") }
    }

    /// true: a text field has focus. false: nothing editable does, so show
    /// the copy card. nil: can't tell; paste anyway (and keep the text on
    /// the clipboard).
    static func editableFocus() -> Bool? {
        let front = NSWorkspace.shared.frontmostApplication
        let name = front?.bundleIdentifier ?? "unknown app"
        let web = showsWebPages(front)
        var (found, error) = focusedElementWithError(front)
        if found == nil, web, let pid = front?.processIdentifier {
            // Chrome answers "nothing" until its accessibility tree is built;
            // asking for it and trying again usually gets the real answer.
            enableAccessibility(for: pid)
            (found, error) = focusedElementWithError(front)
        }
        guard let element = found else {
            lastReason = "\(name): no focused element (AX \(error.rawValue))"
            // .noValue means the app says nothing has focus, which a browser
            // also says while a search box is focused. Any other error means
            // it didn't answer at all.
            return error == .noValue && !web ? false : nil
        }

        let role = stringAttribute(element, kAXRoleAttribute) ?? "no role"
        lastReason = "\(name): \(role)"
        if ["AXTextField", "AXTextArea", "AXComboBox", "AXSearchField"].contains(role) { return true }
        if boolAttribute(element, "AXEditable") == true { return true }
        // Inside a rich-text editor on a web page (contenteditable).
        var ancestor: CFTypeRef?
        if AXUIElementCopyAttributeValue(element, "AXEditableAncestor" as CFString, &ancestor) == .success,
           ancestor != nil {
            return true
        }
        var settable: DarwinBoolean = false
        if AXUIElementIsAttributeSettable(element, kAXSelectedTextRangeAttribute as CFString, &settable) == .success,
           settable.boolValue {
            return true
        }
        if role == "no role" { return nil }
        // The page itself or a plain box on it: browsers report this for
        // ChatGPT's, YouTube's and Google's search and chat boxes too, so
        // it's no proof the paste would go nowhere.
        if web, ["AXWebArea", "AXGroup", "AXGenericElement", "AXUnknown", "AXScrollArea"].contains(role) {
            lastReason += " (web page, pasting anyway)"
            return nil
        }
        // A button, list or anything else that isn't editable: pasting
        // would go nowhere.
        return false
    }

    private static func focusedElement() -> AXUIElement? {
        focusedElementWithError(NSWorkspace.shared.frontmostApplication).0
    }

    /// The focused element, asked of the whole system and, if that doesn't
    /// answer, of the frontmost app itself (Chromium often only answers that).
    private static func focusedElementWithError(_ front: NSRunningApplication?) -> (AXUIElement?, AXError) {
        var value: CFTypeRef?
        var error = AXUIElementCopyAttributeValue(AXUIElementCreateSystemWide(), kAXFocusedUIElementAttribute as CFString, &value)
        if error == .success, let value, CFGetTypeID(value) == AXUIElementGetTypeID() {
            return ((value as! AXUIElement), .success)
        }
        guard let pid = front?.processIdentifier else { return (nil, error) }
        var appValue: CFTypeRef?
        let appError = AXUIElementCopyAttributeValue(AXUIElementCreateApplication(pid), kAXFocusedUIElementAttribute as CFString, &appValue)
        if appError == .success, let appValue, CFGetTypeID(appValue) == AXUIElementGetTypeID() {
            return ((appValue as! AXUIElement), .success)
        }
        // Keep the more telling of the two errors.
        if error != .noValue { error = appError }
        return (nil, error)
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
    /// `keep`: leave the text on the clipboard afterwards, as a fallback for
    /// when we couldn't tell whether a text field had focus.
    static func paste(_ text: String, keep: Bool = false) {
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
        if !keep {
            pasteboard.setData(Data(), forType: NSPasteboard.PasteboardType("org.nspasteboard.TransientType"))
        }
        let ours = pasteboard.changeCount

        pressCommandV()

        DispatchQueue.main.asyncAfter(deadline: .now() + 0.6) {
            guard !keep, pasteboard.changeCount == ours else { return }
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

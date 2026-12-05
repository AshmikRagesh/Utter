// A keyboard shortcut the user picked for one of Utter's actions, and the
// key names shown for it. The JSON shape matches `Shortcut` in lib.rs.
//
// Three kinds:
//   modifier  a modifier key on its own (fn, right ⌥, left ⌃…)
//   key       one ordinary key with no modifiers (B, F5, Esc)
//   combo     modifiers plus a key (⌃⌥Space, ⌘F5)

import AppKit
import Carbon.HIToolbox

struct Shortcut: Codable, Equatable {
    var code: Int64
    /// Generic modifier flags (CGEventFlags raw bits): ⌘ ⌃ ⌥ ⇧ fn. Always 0 for a modifier key on its own.
    var mods: UInt64
    var label: String

    static let fn = Shortcut(code: 63, mods: 0, label: "fn")
    static let esc = Shortcut(code: 53, mods: 0, label: "Esc")

    init(code: Int64, mods: UInt64, label: String? = nil) {
        self.code = code
        self.mods = mods
        self.label = label ?? Keys.label(code: code, mods: mods)
    }

    enum Kind { case modifier, key, combo }

    var kind: Kind {
        if Keys.modifiers[code] != nil { return .modifier }
        return mods == 0 ? .key : .combo
    }

    /// For a modifier key: the flag it sets (⌘ for either ⌘ key).
    var modifierFlag: CGEventFlags { Keys.modifiers[code]?.flag ?? CGEventFlags(rawValue: mods) }

    /// For a modifier key: whether this exact key is down. Left and right keys
    /// are told apart by their device bits, so left ⌘ doesn't count as right ⌘.
    func isDown(_ flags: CGEventFlags) -> Bool {
        guard let m = Keys.modifiers[code] else { return false }
        if m.device == 0 { return flags.contains(m.flag) }
        return flags.rawValue & m.device != 0
    }

    /// For a key or combo: this key press is the shortcut.
    func matches(code: Int64, flags: CGEventFlags, ignoring: CGEventFlags = []) -> Bool {
        guard kind != .modifier, code == self.code else { return false }
        return Keys.mods(flags, code: code) & ~ignoring.rawValue == mods
    }

    /// Typing it puts text in a document (B, ⇧B, Space): fine to hold for talking,
    /// but not for a shortcut that would fire every time you type it.
    var types: Bool {
        guard kind != .modifier, !Keys.functionKeys.contains(code), code != 53 else { return false }
        return mods & ~CGEventFlags.maskShift.rawValue == 0
    }
}

/// The three actions, as Rust sends them.
struct Shortcuts: Codable {
    var talk: Shortcut
    /// nil: double-tap the talk key.
    var handsFree: Shortcut?
    var cancel: Shortcut
}

/// What the recorder reports to the settings window.
struct Recorded: Encodable {
    let code: Int64
    let mods: UInt64
    let label: String
    let typing: Bool
    let modifier: Bool

    init(_ s: Shortcut) {
        code = s.code
        mods = s.mods
        label = s.label
        typing = s.types
        modifier = s.kind == .modifier
    }

    var json: String {
        (try? JSONEncoder().encode(self)).flatMap { String(data: $0, encoding: .utf8) } ?? "null"
    }
}

enum Keys {
    /// The modifiers a shortcut can use.
    static let tracked: CGEventFlags = [.maskCommand, .maskControl, .maskAlternate, .maskShift, .maskSecondaryFn]

    /// Modifier keycodes: the flag each sets and its left/right device bit
    /// (NX_DEVICE…KEYMASK). fn has no device bit.
    static let modifiers: [Int64: (flag: CGEventFlags, device: UInt64, name: String)] = [
        63: (.maskSecondaryFn, 0, "fn"),
        59: (.maskControl, 0x01, "left ⌃"), 62: (.maskControl, 0x2000, "right ⌃"),
        58: (.maskAlternate, 0x20, "left ⌥"), 61: (.maskAlternate, 0x40, "right ⌥"),
        56: (.maskShift, 0x02, "left ⇧"), 60: (.maskShift, 0x04, "right ⇧"),
        55: (.maskCommand, 0x08, "left ⌘"), 54: (.maskCommand, 0x10, "right ⌘"),
    ]

    static let functionKeys: Set<Int64> = [122, 120, 99, 118, 96, 97, 98, 100, 101, 109, 103, 111,
                                           105, 107, 113, 106, 64, 79, 80, 90]

    /// Keys macOS marks with the fn flag on its own (F keys, arrows, Home…),
    /// so fn only counts when it really was part of the shortcut.
    static let fnImplied: Set<Int64> = functionKeys.union([123, 124, 125, 126, 115, 119, 116, 121, 117, 114])

    static func mods(_ flags: CGEventFlags, code: Int64) -> UInt64 {
        var m = flags.intersection(tracked)
        if fnImplied.contains(code) { m.remove(.maskSecondaryFn) }
        return m.rawValue
    }

    private static let named: [Int64: String] = [
        36: "Return", 76: "Enter", 48: "Tab", 49: "Space", 51: "Delete", 117: "⌦", 53: "Esc",
        123: "←", 124: "→", 125: "↓", 126: "↑", 115: "Home", 119: "End", 116: "Page Up", 121: "Page Down",
        114: "Help", 57: "Caps Lock", 179: "🌐",
        122: "F1", 120: "F2", 99: "F3", 118: "F4", 96: "F5", 97: "F6", 98: "F7", 100: "F8",
        101: "F9", 109: "F10", 103: "F11", 111: "F12", 105: "F13", 107: "F14", 113: "F15",
        106: "F16", 64: "F17", 79: "F18", 80: "F19", 90: "F20",
    ]

    /// "fn", "right ⌥", "F5", "⌃⌥Space", "⌘B". Modifiers in Apple's order.
    static func label(code: Int64, mods: UInt64) -> String {
        if let m = modifiers[code] { return m.name }
        let flags = CGEventFlags(rawValue: mods)
        var prefix = ""
        if flags.contains(.maskSecondaryFn) { prefix += "fn " }
        if flags.contains(.maskControl) { prefix += "⌃" }
        if flags.contains(.maskAlternate) { prefix += "⌥" }
        if flags.contains(.maskShift) { prefix += "⇧" }
        if flags.contains(.maskCommand) { prefix += "⌘" }
        return prefix + name(code)
    }

    /// The key's name on the current keyboard layout.
    static func name(_ code: Int64) -> String {
        if let n = named[code] { return n }
        if let c = character(code), !c.isEmpty { return c.uppercased() }
        return "Key \(code)"
    }

    private static func character(_ code: Int64) -> String? {
        guard let source = TISCopyCurrentKeyboardLayoutInputSource()?.takeRetainedValue(),
              let raw = TISGetInputSourceProperty(source, kTISPropertyUnicodeKeyLayoutData) else { return nil }
        let data = Unmanaged<CFData>.fromOpaque(raw).takeUnretainedValue() as Data
        return data.withUnsafeBytes { buffer -> String? in
            guard let layout = buffer.baseAddress?.assumingMemoryBound(to: UCKeyboardLayout.self) else { return nil }
            var dead: UInt32 = 0
            var chars = [UniChar](repeating: 0, count: 4)
            var length = 0
            let status = UCKeyTranslate(layout, UInt16(code), UInt16(kUCKeyActionDisplay), 0,
                                        UInt32(LMGetKbdType()), OptionBits(kUCKeyTranslateNoDeadKeysBit),
                                        &dead, chars.count, &length, &chars)
            guard status == noErr, length > 0 else { return nil }
            let s = String(utf16CodeUnits: chars, count: length).trimmingCharacters(in: .whitespacesAndNewlines)
            return s.isEmpty ? nil : s
        }
    }
}

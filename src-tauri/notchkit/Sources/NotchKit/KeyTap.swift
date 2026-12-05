// Low-level keyboard listener for the talk key (fn by default; the user can
// pick another in Settings).
//
//   hold the key ≥ holdDelay → dictate, release to paste
//   double-tap the key       → hands-free; tap it again to finish
//   the key + another key    → a shortcut (fn + ←, right ⌘ + C): left alone
//
// Modifier keys (fn, right ⌥, right ⌘) are never swallowed, so shortcuts and
// other apps keep seeing them. B is the exception: it's a letter, so we hold
// it back and type it ourselves when it turns out to be a "b". "Typing" means
// another key was pressed within the last 0.6 s; only a key pressed "cold"
// opens the mic early, so typing (even "bubble") is never delayed or hijacked.

import AppKit

/// The keys Utter can listen to. Raw values match `Hotkey` in lib.rs.
enum Hotkey: String {
    case fn, rightOption = "right_option", rightCommand = "right_command", b

    var keycode: Int64 {
        switch self {
        case .fn: return 63
        case .rightOption: return 61
        case .rightCommand: return 54
        case .b: return 11
        }
    }

    var isModifier: Bool { self != .b }

    /// How the island names it: "Double-tap fn to talk hands-free".
    var label: String {
        switch self {
        case .fn: return "fn"
        case .rightOption: return "right ⌥"
        case .rightCommand: return "right ⌘"
        case .b: return "B"
        }
    }

    /// The modifier flag this key sets.
    var flag: CGEventFlags {
        switch self {
        case .fn: return .maskSecondaryFn
        case .rightOption: return .maskAlternate
        case .rightCommand: return .maskCommand
        case .b: return []
        }
    }

    /// Whether this modifier is down. Right ⌥ and ⌘ use the device bits
    /// (NX_DEVICERALTKEYMASK, NX_DEVICERCMDKEYMASK) so the left ones don't count.
    func isDown(_ flags: CGEventFlags) -> Bool {
        switch self {
        case .fn: return flags.contains(.maskSecondaryFn)
        case .rightOption: return flags.rawValue & 0x40 != 0
        case .rightCommand: return flags.rawValue & 0x10 != 0
        case .b: return false
        }
    }
}

final class KeyTap {
    static let shared = KeyTap()
    static let marker: Int64 = 0x5554_5452 // events we post ourselves

    private(set) var hotkey: Hotkey = .fn

    private let escKey: Int64 = 53
    private let typingWindow: TimeInterval = 0.6
    private let doubleTapWindow: TimeInterval = 0.28
    // Modifier keys never type anything, so the island can open at once.
    // A press shorter than `tapMax` is a tap: the island waits
    // `modifierDoubleTap` for a second one before going away.
    private let modifierDelay: TimeInterval = 0.05
    private let tapMax: TimeInterval = 0.3
    private let modifierDoubleTap: TimeInterval = 0.38
    /// The Globe key's own key event, sent alongside fn on newer keyboards.
    private let globeKey: Int64 = 179
    private let modifierFlags: CGEventFlags = [.maskCommand, .maskControl, .maskAlternate, .maskShift, .maskSecondaryFn]

    private var tap: CFMachPort?
    private var retryTimer: Timer?

    private var lastOtherKeyAt: TimeInterval = 0
    private var pressedAt: TimeInterval = 0
    private var keyDown = false
    private var cold = false
    private var holdFired = false
    private var swallowRelease = false
    /// The press turned out to be typing or a shortcut, not talking.
    private var abandoned = false
    private var holdWork: DispatchWorkItem?
    private var secondTapWork: DispatchWorkItem?

    private var controller: Controller { Controller.shared }

    // MARK: install

    func install() -> Bool {
        let options = [kAXTrustedCheckOptionPrompt.takeUnretainedValue() as String: true] as CFDictionary
        if AXIsProcessTrustedWithOptions(options), createTap() { return true }
        scheduleRetry()
        return false
    }

    /// Switch keys. Anything half-done with the old key is dropped.
    func use(_ key: Hotkey) {
        guard key != hotkey else { return }
        holdWork?.cancel()
        holdWork = nil
        secondTapWork?.cancel()
        secondTapWork = nil
        keyDown = false
        controller.disarm()
        hotkey = key
        log("talk key: \(key.rawValue)")
    }

    private func scheduleRetry() {
        guard retryTimer == nil else { return }
        retryTimer = Timer.scheduledTimer(withTimeInterval: 2, repeats: true) { [weak self] timer in
            guard let self, AXIsProcessTrusted(), self.createTap() else { return }
            timer.invalidate()
            self.retryTimer = nil
        }
    }

    private func createTap() -> Bool {
        if tap != nil { return true }
        let mask = (1 << CGEventType.keyDown.rawValue)
            | (1 << CGEventType.keyUp.rawValue)
            | (1 << CGEventType.flagsChanged.rawValue)
        guard let tap = CGEvent.tapCreate(
            tap: .cgSessionEventTap,
            place: .headInsertEventTap,
            options: .defaultTap,
            eventsOfInterest: CGEventMask(mask),
            callback: { _, type, event, _ in KeyTap.shared.handle(type, event) },
            userInfo: nil
        ) else { return false }
        self.tap = tap
        let source = CFMachPortCreateRunLoopSource(nil, tap, 0)
        CFRunLoopAddSource(CFRunLoopGetMain(), source, .commonModes)
        CGEvent.tapEnable(tap: tap, enable: true)
        return true
    }

    // MARK: event handling (main thread)

    fileprivate func handle(_ type: CGEventType, _ event: CGEvent) -> Unmanaged<CGEvent>? {
        let pass = Unmanaged.passUnretained(event)
        if type == .tapDisabledByTimeout || type == .tapDisabledByUserInput {
            if let tap { CGEvent.tapEnable(tap: tap, enable: true) }
            return pass
        }
        if event.getIntegerValueField(.eventSourceUserData) == KeyTap.marker { return pass }

        let code = event.getIntegerValueField(.keyboardEventKeycode)
        let now = ProcessInfo.processInfo.systemUptime

        if hotkey.isModifier {
            switch type {
            case .flagsChanged: return modifierChanged(event, code: code, now: now)
            case .keyDown: return otherKeyPressed(event, code: code, now: now)
            default: return pass
            }
        }

        let modifiers = event.flags.intersection(modifierFlags.union(.maskAlphaShift))
        let plainB = code == hotkey.keycode && modifiers.isEmpty
        switch type {
        case .keyDown where plainB || (code == hotkey.keycode && keyDown):
            return pressed(event, now)
        case .keyUp where code == hotkey.keycode && keyDown:
            return released()
        case .keyDown:
            return otherKeyPressed(event, code: code, now: now)
        default:
            return pass
        }
    }

    /// fn, ⌥, ⌘, ⇧, ⌃ or caps lock went down or up.
    private func modifierChanged(_ event: CGEvent, code: Int64, now: TimeInterval) -> Unmanaged<CGEvent>? {
        let pass = Unmanaged.passUnretained(event)
        if code == hotkey.keycode {
            let down = hotkey.isDown(event.flags)
            if down && !keyDown {
                // Held together with another modifier (⌘ fn…): a shortcut.
                let others = event.flags.intersection(modifierFlags).subtracting(hotkey.flag)
                if others.isEmpty { _ = pressed(event, now) }
            } else if !down && keyDown {
                _ = released()
            }
            return pass
        }
        // Another modifier joined in before the hold started: a shortcut.
        if keyDown && !holdFired && !swallowRelease { abandon() }
        return pass
    }

    private func pressed(_ event: CGEvent, _ now: TimeInterval) -> Unmanaged<CGEvent>? {
        if event.getIntegerValueField(.keyboardEventAutorepeat) != 0 || keyDown { return nil }
        keyDown = true
        holdFired = false
        swallowRelease = false
        abandoned = false

        if controller.phase == .card { controller.dismissCard() }

        // Hands-free is running: this tap finishes it.
        if controller.phase == .listening && controller.locked {
            controller.finish()
            swallowRelease = true
            return nil
        }
        // Second tap of a double-tap: go hands-free.
        if let pending = secondTapWork {
            pending.cancel()
            secondTapWork = nil
            if controller.phase == .listening {
                controller.goHandsFree()
            } else {
                controller.beginListening(handsFree: true)
            }
            swallowRelease = true
            return nil
        }

        pressedAt = now
        cold = now - lastOtherKeyAt > typingWindow
        if cold || hotkey.isModifier { controller.arm() } // open the mic now so the first word isn't lost

        let modifier = hotkey.isModifier
        let work = DispatchWorkItem { [weak self] in
            guard let self, self.keyDown, !self.abandoned, !self.swallowRelease else { return }
            self.holdFired = true
            self.controller.beginListening(handsFree: false, sound: !modifier)
            if modifier {
                // Still held after a tap's length: it's dictation, say so.
                DispatchQueue.main.asyncAfter(deadline: .now() + self.tapMax - self.modifierDelay) { [weak self] in
                    guard let self, self.keyDown else { return }
                    self.controller.confirmListening()
                }
            }
        }
        holdWork = work
        let delay = modifier ? modifierDelay : controller.holdDelay
        DispatchQueue.main.asyncAfter(deadline: .now() + delay, execute: work)
        return nil
    }

    private func released() -> Unmanaged<CGEvent>? {
        keyDown = false
        holdWork?.cancel()
        holdWork = nil
        if swallowRelease || abandoned { return nil }
        if hotkey.isModifier {
            let held = ProcessInfo.processInfo.systemUptime - pressedAt
            if held >= tapMax {
                if holdFired && !controller.locked { controller.finish() }
                else if !holdFired { controller.disarm() }
                return nil
            }
            // A tap. The island may already be up: keep it there briefly in
            // case a second tap follows (hands-free); otherwise let it go.
            let work = DispatchWorkItem { [weak self] in
                guard let self else { return }
                self.secondTapWork = nil
                self.dropTap()
            }
            secondTapWork = work
            DispatchQueue.main.asyncAfter(deadline: .now() + modifierDoubleTap, execute: work)
            return nil
        }
        if holdFired {
            if !controller.locked { controller.finish() }
            return nil
        }
        // A quick tap. Wait briefly to see if a second tap follows. B only
        // waits when it came "cold"; mid-typing it's just a letter.
        if cold {
            let work = DispatchWorkItem { [weak self] in
                guard let self else { return }
                self.secondTapWork = nil
                self.controller.disarm()
                self.typeKey()
            }
            secondTapWork = work
            DispatchQueue.main.asyncAfter(deadline: .now() + doubleTapWindow, execute: work)
        } else {
            controller.disarm()
            typeKey()
        }
        return nil
    }

    /// The press wasn't for Utter after all.
    private func abandon() {
        holdWork?.cancel()
        abandoned = true
        dropTap()
    }

    /// Put away whatever a tap or shortcut opened: the island if it showed, else just the mic.
    private func dropTap() {
        if controller.phase == .listening && !controller.locked {
            controller.cancel(quietly: true)
        } else {
            controller.disarm()
        }
    }

    private func otherKeyPressed(_ event: CGEvent, code: Int64, now: TimeInterval) -> Unmanaged<CGEvent>? {
        var modifiers = event.flags.intersection(modifierFlags.union(.maskAlphaShift))
        if keyDown { modifiers.subtract(hotkey.flag) }
        if code == escKey && modifiers.isEmpty && controller.capturesEscape {
            controller.cancel()
            if keyDown { swallowRelease = true; holdWork?.cancel() }
            return nil
        }
        lastOtherKeyAt = now

        if hotkey.isModifier {
            // fn's own Globe event isn't "another key".
            if code == globeKey || code == hotkey.keycode { return Unmanaged.passUnretained(event) }
            if keyDown && !swallowRelease && !controller.locked {
                // A shortcut (fn + ←, right ⌘ + C, holding fn then ↓ for
                // Page Down): this press was never meant as dictation.
                abandon()
                swallowRelease = true
            }
            if let pending = secondTapWork {
                pending.cancel()
                secondTapWork = nil
                dropTap()
            }
            return Unmanaged.passUnretained(event)
        }

        // B is down but not yet a "hold", and another key arrived: the user is
        // typing (key rollover, like "ab-o-ut"). Emit the b first, then this key.
        if keyDown && !holdFired && !swallowRelease {
            holdWork?.cancel()
            abandoned = true
            controller.disarm()
            typeKey()
            return repost(event)
        }
        // Waiting to see if a tap becomes a double-tap, but another key came:
        // it was a "b".
        if let pending = secondTapWork {
            pending.cancel()
            secondTapWork = nil
            controller.disarm()
            typeKey()
            return repost(event)
        }
        return Unmanaged.passUnretained(event)
    }

    // MARK: posting keys

    /// Types the letter we held back (B only).
    private func typeKey() {
        let source = CGEventSource(stateID: .combinedSessionState)
        for down in [true, false] {
            guard let e = CGEvent(keyboardEventSource: source, virtualKey: CGKeyCode(hotkey.keycode), keyDown: down) else { continue }
            e.flags = []
            e.setIntegerValueField(.eventSourceUserData, value: KeyTap.marker)
            e.post(tap: .cgSessionEventTap)
        }
    }

    /// Swallow the original and post a copy after our "b", so order is kept.
    private func repost(_ event: CGEvent) -> Unmanaged<CGEvent>? {
        if let copy = event.copy() {
            copy.setIntegerValueField(.eventSourceUserData, value: KeyTap.marker)
            copy.post(tap: .cgSessionEventTap)
        }
        return nil
    }
}

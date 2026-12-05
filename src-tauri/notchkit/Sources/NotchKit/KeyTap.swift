// Low-level keyboard listener for Utter's three shortcuts, all set in Settings:
//
//   talk (fn by default)   hold → dictate, release to paste
//                          double-tap → hands-free, unless hands-free has its own key
//                          with another key (fn + ←, right ⌘ + C) → a shortcut, left alone
//   hands-free (optional)  press → start talking hands-free; press again to finish
//   cancel (Esc)           while the island is up → stop, paste nothing
//
// Modifier keys (fn, right ⌥…) are never swallowed, so shortcuts and other apps
// keep seeing them. A talk key that types (B) is held back and typed by us when
// it turns out to be a letter. "Typing" means another key was pressed within the
// last 0.6 s; only a key pressed "cold" opens the mic early, so typing (even
// "bubble") is never delayed or hijacked. Combos (⌃⌥Space) never type, so they
// work like modifiers: the island opens at once.
//
// Settings can also ask us to record a new shortcut: the next key, combo or lone
// modifier is reported instead of acted on. Esc on its own stops recording.

import AppKit

final class KeyTap {
    static let shared = KeyTap()
    static let marker: Int64 = 0x5554_5452 // events we post ourselves

    private(set) var talk: Shortcut = .fn
    private(set) var handsFreeKey: Shortcut?
    private(set) var cancelKey: Shortcut = .esc

    private let typingWindow: TimeInterval = 0.6
    private let doubleTapWindow: TimeInterval = 0.28
    // Keys that never type open the island at once. A press shorter than
    // `tapMax` is a tap: the island waits `instantDoubleTap` for a second one
    // before going away.
    private let instantDelay: TimeInterval = 0.05
    private let tapMax: TimeInterval = 0.3
    private let instantDoubleTap: TimeInterval = 0.38
    /// The Globe key's own key event, sent alongside fn on newer keyboards.
    private let globeKey: Int64 = 179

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
    /// A key whose press we acted on (hands-free, cancel, recording): eat its release too.
    private var swallowUp: Int64?
    /// When a lone-modifier hands-free key went down, if nothing else has happened since.
    private var handsFreeTapAt: TimeInterval?

    private var recorder: ((Shortcut?) -> Void)?
    /// The lone modifier being recorded, if no other key joins it.
    private var recordingModifier: Int64?

    private var controller: Controller { Controller.shared }

    /// The talk key never types, so there's nothing to wait for before opening the island.
    private var instant: Bool { talk.kind != .key }
    private var doubleTapForHandsFree: Bool { handsFreeKey == nil }

    // MARK: install

    func install() -> Bool {
        let options = [kAXTrustedCheckOptionPrompt.takeUnretainedValue() as String: true] as CFDictionary
        if AXIsProcessTrustedWithOptions(options), createTap() { return true }
        scheduleRetry()
        return false
    }

    /// New shortcuts from Settings. Anything half-done with the old talk key is dropped.
    func use(_ shortcuts: Shortcuts) {
        if shortcuts.talk != talk { reset() }
        talk = shortcuts.talk
        handsFreeKey = shortcuts.handsFree
        cancelKey = shortcuts.cancel
        handsFreeTapAt = nil
        log("shortcuts: talk \(talk.label), hands-free \(handsFreeKey?.label ?? "double-tap"), cancel \(cancelKey.label)")
    }

    private func reset() {
        holdWork?.cancel()
        holdWork = nil
        secondTapWork?.cancel()
        secondTapWork = nil
        keyDown = false
        controller.disarm()
    }

    // MARK: recording a new shortcut

    /// Reports the next shortcut pressed, or nil if recording was stopped (Esc,
    /// or `stopRecording`). Replacing a recording drops the old one silently.
    func record(_ done: @escaping (Shortcut?) -> Void) {
        guard tap != nil else { done(nil); return }
        reset()
        recorder = done
        recordingModifier = nil
        log("recording a shortcut")
    }

    func stopRecording() { finishRecording(nil) }

    private func finishRecording(_ shortcut: Shortcut?) {
        guard let done = recorder else { return }
        recorder = nil
        recordingModifier = nil
        log(shortcut.map { "recorded \($0.label)" } ?? "recording stopped")
        done(shortcut)
    }

    private func recordEvent(_ type: CGEventType, _ event: CGEvent, code: Int64) -> Unmanaged<CGEvent>? {
        let pass = Unmanaged.passUnretained(event)
        switch type {
        case .flagsChanged:
            guard let m = Keys.modifiers[code] else { return pass }
            let key = Shortcut(code: code, mods: 0)
            if key.isDown(event.flags) {
                // Only a modifier pressed on its own can be a shortcut by itself.
                let others = event.flags.intersection(Keys.tracked).subtracting(m.flag)
                recordingModifier = others.isEmpty ? code : nil
            } else if recordingModifier == code {
                finishRecording(key)
            } else {
                recordingModifier = nil
            }
            return pass
        case .keyDown:
            if code == globeKey { return pass }
            recordingModifier = nil
            if event.getIntegerValueField(.keyboardEventAutorepeat) != 0 { return nil }
            let mods = Keys.mods(event.flags, code: code)
            swallowUp = code
            finishRecording(code == Shortcut.esc.code && mods == 0 ? nil : Shortcut(code: code, mods: mods))
            return nil
        default:
            return pass
        }
    }

    // MARK: tap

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

        if type == .keyUp, let held = swallowUp, held == code {
            swallowUp = nil
            return nil
        }
        if recorder != nil { return recordEvent(type, event, code: code) }
        if let handled = handsFreeEvent(type, event, code: code, now: now) { return handled }

        switch talk.kind {
        case .modifier:
            switch type {
            case .flagsChanged: return modifierChanged(event, code: code, now: now)
            case .keyDown: return otherKeyPressed(event, code: code, now: now)
            default: return pass
            }
        case .combo:
            switch type {
            case .keyDown where code == talk.code && (keyDown || talk.matches(code: code, flags: event.flags)):
                return pressed(event, now)
            case .keyUp where code == talk.code && keyDown:
                return released()
            case .keyDown:
                return otherKeyPressed(event, code: code, now: now)
            default:
                return pass
            }
        case .key:
            // Caps lock on makes it a capital letter: typing, not talking.
            let plain = !event.flags.contains(.maskAlphaShift) && talk.matches(code: code, flags: event.flags)
            switch type {
            case .keyDown where plain || (code == talk.code && keyDown):
                return pressed(event, now)
            case .keyUp where code == talk.code && keyDown:
                return released()
            case .keyDown:
                return otherKeyPressed(event, code: code, now: now)
            default:
                return pass
            }
        }
    }

    /// The hands-free key, if it has one. Returns nil when the event isn't for it.
    private func handsFreeEvent(_ type: CGEventType, _ event: CGEvent, code: Int64, now: TimeInterval) -> Unmanaged<CGEvent>?? {
        guard let key = handsFreeKey else { return nil }
        if key.kind == .modifier {
            // A lone modifier: a quick tap with nothing else pressed toggles hands-free.
            // It's never swallowed, so its shortcuts keep working.
            switch type {
            case .flagsChanged where code == key.code:
                if key.isDown(event.flags) {
                    let others = event.flags.intersection(Keys.tracked).subtracting(key.modifierFlag)
                    handsFreeTapAt = others.isEmpty ? now : nil
                } else if let at = handsFreeTapAt, now - at < tapMax {
                    handsFreeTapAt = nil
                    toggleHandsFree()
                } else {
                    handsFreeTapAt = nil
                }
            case .flagsChanged, .keyDown:
                if code != globeKey { handsFreeTapAt = nil }
            default:
                break
            }
            return nil
        }
        guard type == .keyDown else { return nil }
        var ignoring: CGEventFlags = []
        if keyDown && talk.kind == .modifier { ignoring = talk.modifierFlag }
        guard key.matches(code: code, flags: event.flags, ignoring: ignoring) else { return nil }
        if event.getIntegerValueField(.keyboardEventAutorepeat) == 0 {
            swallowUp = code
            toggleHandsFree()
        }
        return .some(nil)
    }

    private func toggleHandsFree() {
        switch controller.phase {
        case .listening:
            if controller.locked { controller.finish() } else { controller.goHandsFree() }
        case .writing:
            return
        default:
            secondTapWork?.cancel()
            secondTapWork = nil
            if controller.phase == .card { controller.dismissCard() }
            controller.beginListening(handsFree: true)
        }
        // The talk key was down too: its release is now part of this.
        if keyDown { swallowRelease = true; holdWork?.cancel() }
    }

    /// fn, ⌥, ⌘, ⇧, ⌃ or caps lock went down or up.
    private func modifierChanged(_ event: CGEvent, code: Int64, now: TimeInterval) -> Unmanaged<CGEvent>? {
        let pass = Unmanaged.passUnretained(event)
        if code == talk.code {
            let down = talk.isDown(event.flags)
            if down && !keyDown {
                // Held together with another modifier (⌘ fn…): a shortcut.
                let others = event.flags.intersection(Keys.tracked).subtracting(talk.modifierFlag)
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
        if cold || instant { controller.arm() } // open the mic now so the first word isn't lost

        let instant = self.instant
        let work = DispatchWorkItem { [weak self] in
            guard let self, self.keyDown, !self.abandoned, !self.swallowRelease else { return }
            self.holdFired = true
            self.controller.beginListening(handsFree: false, sound: !instant)
            if instant {
                // Still held after a tap's length: it's dictation, say so.
                DispatchQueue.main.asyncAfter(deadline: .now() + self.tapMax - self.instantDelay) { [weak self] in
                    guard let self, self.keyDown else { return }
                    self.controller.confirmListening()
                }
            }
        }
        holdWork = work
        DispatchQueue.main.asyncAfter(deadline: .now() + (instant ? instantDelay : controller.holdDelay), execute: work)
        return nil
    }

    private func released() -> Unmanaged<CGEvent>? {
        keyDown = false
        holdWork?.cancel()
        holdWork = nil
        if swallowRelease || abandoned { return nil }
        if instant {
            let held = ProcessInfo.processInfo.systemUptime - pressedAt
            if held >= tapMax {
                if holdFired && !controller.locked { controller.finish() }
                else if !holdFired { controller.disarm() }
                return nil
            }
            // A tap. The island may already be up: keep it there briefly in
            // case a second tap follows (hands-free); otherwise let it go.
            guard doubleTapForHandsFree else { dropTap(); return nil }
            let work = DispatchWorkItem { [weak self] in
                guard let self else { return }
                self.secondTapWork = nil
                self.dropTap()
            }
            secondTapWork = work
            DispatchQueue.main.asyncAfter(deadline: .now() + instantDoubleTap, execute: work)
            return nil
        }
        if holdFired {
            if !controller.locked { controller.finish() }
            return nil
        }
        // A quick tap. Wait briefly to see if a second tap follows. A typing
        // key only waits when it came "cold"; mid-typing it's just a letter.
        if cold && doubleTapForHandsFree {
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
        // While the talk key is held, its own modifiers aren't part of the cancel key.
        var ignoring: CGEventFlags = []
        if keyDown { ignoring = talk.kind == .modifier ? talk.modifierFlag : CGEventFlags(rawValue: talk.mods) }
        if cancelKey.matches(code: code, flags: event.flags, ignoring: ignoring) && controller.capturesEscape {
            if event.getIntegerValueField(.keyboardEventAutorepeat) == 0 { controller.cancel() }
            swallowUp = code
            if keyDown { swallowRelease = true; holdWork?.cancel() }
            return nil
        }
        lastOtherKeyAt = now

        if instant {
            // fn's own Globe event isn't "another key".
            if code == globeKey || code == talk.code { return Unmanaged.passUnretained(event) }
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

        // The talk key is down but not yet a "hold", and another key arrived: the
        // user is typing (key rollover, like "ab-o-ut"). Emit the letter first, then this key.
        if keyDown && !holdFired && !swallowRelease {
            holdWork?.cancel()
            abandoned = true
            controller.disarm()
            typeKey()
            return repost(event)
        }
        // Waiting to see if a tap becomes a double-tap, but another key came:
        // it was a letter.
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

    /// Types the key we held back (a talk key that types, like B).
    private func typeKey() {
        let source = CGEventSource(stateID: .combinedSessionState)
        for down in [true, false] {
            guard let e = CGEvent(keyboardEventSource: source, virtualKey: CGKeyCode(talk.code), keyDown: down) else { continue }
            e.flags = []
            e.setIntegerValueField(.eventSourceUserData, value: KeyTap.marker)
            e.post(tap: .cgSessionEventTap)
        }
    }

    /// Swallow the original and post a copy after our letter, so order is kept.
    private func repost(_ event: CGEvent) -> Unmanaged<CGEvent>? {
        if let copy = event.copy() {
            copy.setIntegerValueField(.eventSourceUserData, value: KeyTap.marker)
            copy.post(tap: .cgSessionEventTap)
        }
        return nil
    }
}

// Low-level keyboard listener for the B key.
//
//   hold B ≥ holdDelay   → dictate, release to paste
//   double-tap B         → hands-free; tap B again to finish
//   B while typing       → just a "b", in the right order
//
// "Typing" means another key was pressed within the last 0.6 s. Only a B
// pressed "cold" opens the mic early or waits to see if a second tap follows,
// so normal typing (even "bubble") is never delayed or hijacked.

import AppKit

final class KeyTap {
    static let shared = KeyTap()
    static let marker: Int64 = 0x5554_5452 // events we post ourselves

    private let bKey: Int64 = 11
    private let escKey: Int64 = 53
    private let typingWindow: TimeInterval = 0.6
    private let doubleTapWindow: TimeInterval = 0.28

    private var tap: CFMachPort?
    private var retryTimer: Timer?

    private var lastOtherKeyAt: TimeInterval = 0
    private var bDown = false
    private var cold = false
    private var holdFired = false
    private var swallowRelease = false
    private var typedAsLetter = false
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
        let mask = (1 << CGEventType.keyDown.rawValue) | (1 << CGEventType.keyUp.rawValue)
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
        let modifiers = event.flags.intersection([.maskCommand, .maskControl, .maskAlternate, .maskShift, .maskAlphaShift, .maskSecondaryFn])
        let plainB = code == bKey && modifiers.isEmpty

        switch type {
        case .keyDown where plainB || (code == bKey && bDown):
            return bPressed(event, now)
        case .keyUp where code == bKey && bDown:
            return bReleased()
        case .keyDown:
            return otherKeyPressed(event, code: code, plain: modifiers.isEmpty, now: now)
        default:
            return pass
        }
    }

    private func bPressed(_ event: CGEvent, _ now: TimeInterval) -> Unmanaged<CGEvent>? {
        if event.getIntegerValueField(.keyboardEventAutorepeat) != 0 || bDown { return nil }
        bDown = true
        holdFired = false
        swallowRelease = false
        typedAsLetter = false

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
            controller.beginListening(handsFree: true)
            swallowRelease = true
            return nil
        }

        cold = now - lastOtherKeyAt > typingWindow
        if cold { controller.arm() } // open the mic now so the first word isn't lost

        let work = DispatchWorkItem { [weak self] in
            guard let self, self.bDown, !self.typedAsLetter, !self.swallowRelease else { return }
            self.holdFired = true
            self.controller.beginListening(handsFree: false)
        }
        holdWork = work
        DispatchQueue.main.asyncAfter(deadline: .now() + controller.holdDelay, execute: work)
        return nil
    }

    private func bReleased() -> Unmanaged<CGEvent>? {
        bDown = false
        holdWork?.cancel()
        holdWork = nil
        if swallowRelease || typedAsLetter { return nil }
        if holdFired {
            if !controller.locked { controller.finish() }
            return nil
        }
        // A quick tap. If B came "cold", wait briefly for a second tap.
        if cold {
            let work = DispatchWorkItem { [weak self] in
                guard let self else { return }
                self.secondTapWork = nil
                self.controller.disarm()
                self.typeB()
            }
            secondTapWork = work
            DispatchQueue.main.asyncAfter(deadline: .now() + doubleTapWindow, execute: work)
        } else {
            controller.disarm()
            typeB()
        }
        return nil
    }

    private func otherKeyPressed(_ event: CGEvent, code: Int64, plain: Bool, now: TimeInterval) -> Unmanaged<CGEvent>? {
        if code == escKey && plain && controller.capturesEscape {
            controller.cancel()
            if bDown { swallowRelease = true; holdWork?.cancel() }
            return nil
        }
        lastOtherKeyAt = now

        // B is down but not yet a "hold", and another key arrived: the user is
        // typing (key rollover, like "ab-o-ut"). Emit the b first, then this key.
        if bDown && !holdFired && !swallowRelease {
            holdWork?.cancel()
            typedAsLetter = true
            controller.disarm()
            typeB()
            return repost(event)
        }
        // Waiting to see if a tap becomes a double-tap, but another key came:
        // it was a "b".
        if let pending = secondTapWork {
            pending.cancel()
            secondTapWork = nil
            controller.disarm()
            typeB()
            return repost(event)
        }
        return Unmanaged.passUnretained(event)
    }

    // MARK: posting keys

    private func typeB() {
        let source = CGEventSource(stateID: .combinedSessionState)
        for down in [true, false] {
            guard let e = CGEvent(keyboardEventSource: source, virtualKey: CGKeyCode(bKey), keyDown: down) else { continue }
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

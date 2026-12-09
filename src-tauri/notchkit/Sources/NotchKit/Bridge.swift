// The C interface Rust calls. Rust owns audio + Whisper; Swift owns the
// keyboard, the notch island, focus detection, pasting and the wording.

import AppKit
import AVFoundation

public typealias UtterStart = @convention(c) () -> Void
public typealias UtterStop = @convention(c) (Bool) -> Void
public typealias UtterLog = @convention(c) (UnsafePointer<CChar>?) -> Void

enum Bridge {
    static var start: UtterStart?
    static var stop: UtterStop?
    static var logger: UtterLog?
}

/// One line in ~/Library/Logs/Utter/utter.log. Never pass what the user said.
func log(_ message: String) {
    message.withCString { Bridge.logger?($0) }
}

/// Problems Rust can report. Keep in sync with `Problem` in notch.rs.
enum Problem: Int32 {
    case modelLoading = 1, modelMissing = 2, microphone = 3, transcription = 4
}

/// Call once on the main thread at launch. Returns false if Accessibility
/// isn't granted yet (it keeps retrying in the background until it is).
@_cdecl("notch_setup")
public func notch_setup(_ start: UtterStart, _ stop: UtterStop, _ logger: UtterLog, _ holdMs: Int32) -> Bool {
    Bridge.start = start
    Bridge.stop = stop
    Bridge.logger = logger
    let controller = Controller.shared
    controller.holdDelay = Double(holdMs) / 1000
    controller.setUp()
    Ducking.recover()
    let ok = KeyTap.shared.install()
    log("key listener \(ok ? "ready" : "waiting for Accessibility access"), mic access: \(Microphone.describe())")
    return ok
}

/// Mic loudness, 0...1, about 60 times a second while recording.
@_cdecl("notch_level")
public func notch_level(_ value: Float) {
    DispatchQueue.main.async { Controller.shared.receiveLevel(CGFloat(value)) }
}

/// The finished transcript. Empty means nothing was heard.
@_cdecl("notch_result")
public func notch_result(_ text: UnsafePointer<CChar>?) {
    let string = text.map { String(cString: $0) } ?? ""
    DispatchQueue.main.async { Controller.shared.receiveResult(string) }
}

/// Your words so far, while you're still talking.
@_cdecl("notch_live")
public func notch_live(_ text: UnsafePointer<CChar>?) {
    let string = text.map { String(cString: $0) } ?? ""
    DispatchQueue.main.async { Controller.shared.receiveLive(string) }
}

/// Test mode (see `test_audio` in lib.rs): a hands-free dictation of `seconds`.
@_cdecl("notch_test_talk")
public func notch_test_talk(_ seconds: Double) {
    DispatchQueue.main.async {
        let controller = Controller.shared
        controller.beginListening(handsFree: true)
        DispatchQueue.main.asyncAfter(deadline: .now() + seconds) { controller.finish() }
    }
}

@_cdecl("notch_error")
public func notch_error(_ kind: Int32, _ detail: UnsafePointer<CChar>?) {
    let problem = Problem(rawValue: kind) ?? .transcription
    DispatchQueue.main.async { Controller.shared.receiveProblem(problem) }
}

@_cdecl("notch_accessibility_granted")
public func notch_accessibility_granted() -> Bool {
    AXIsProcessTrusted()
}

/// 0 not asked yet, 1 restricted, 2 denied, 3 allowed.
@_cdecl("notch_microphone_status")
public func notch_microphone_status() -> Int32 {
    Int32(AVCaptureDevice.authorizationStatus(for: .audio).rawValue)
}

@_cdecl("notch_request_microphone")
public func notch_request_microphone() {
    DispatchQueue.main.async { Microphone.request() }
}

enum Microphone {
    static var status: AVAuthorizationStatus { AVCaptureDevice.authorizationStatus(for: .audio) }
    static var allowed: Bool { status == .authorized }

    static func describe() -> String {
        switch status {
        case .authorized: return "allowed"
        case .notDetermined: return "not asked yet"
        case .denied: return "denied"
        case .restricted: return "restricted"
        @unknown default: return "unknown"
        }
    }

    static func request(then done: ((Bool) -> Void)? = nil) {
        guard status == .notDetermined else { done?(allowed); return }
        log("asking for microphone access")
        AVCaptureDevice.requestAccess(for: .audio) { granted in
            log("microphone access \(granted ? "allowed" : "denied")")
            DispatchQueue.main.async { done?(granted) }
        }
    }

    static func openSettings() {
        if let url = URL(string: "x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone") {
            NSWorkspace.shared.open(url)
        }
    }
}

/// The shortcuts, as JSON: {"talk": {code, mods, label}, "hands_free": … or null, "cancel": …}.
@_cdecl("notch_set_shortcuts")
public func notch_set_shortcuts(_ json: UnsafePointer<CChar>?) {
    guard let json else { return }
    let decoder = JSONDecoder()
    decoder.keyDecodingStrategy = .convertFromSnakeCase
    guard let shortcuts = try? decoder.decode(Shortcuts.self, from: Data(String(cString: json).utf8)) else {
        log("couldn't read shortcuts")
        return
    }
    DispatchQueue.main.async { KeyTap.shared.use(shortcuts) }
}

public typealias UtterRecorded = @convention(c) (UnsafePointer<CChar>?) -> Void

/// Report the next shortcut pressed as JSON (`Recorded`), or null if stopped.
@_cdecl("notch_record_shortcut")
public func notch_record_shortcut(_ done: UtterRecorded) {
    DispatchQueue.main.async {
        KeyTap.shared.record { shortcut in
            if let shortcut { Recorded(shortcut).json.withCString { done($0) } } else { done(nil) }
        }
    }
}

@_cdecl("notch_stop_recording")
public func notch_stop_recording() {
    DispatchQueue.main.async { KeyTap.shared.stopRecording() }
}

/// What macOS does when fn (🌐) is pressed alone, from Keyboard settings:
/// 0 nothing, 1 change input source, 2 emoji & symbols, 3 start dictation,
/// -1 never set (the system default, which does something).
@_cdecl("notch_fn_usage")
public func notch_fn_usage() -> Int32 {
    let domain = "com.apple.HIToolbox" as CFString
    CFPreferencesAppSynchronize(domain)
    guard let value = CFPreferencesCopyAppValue("AppleFnUsageType" as CFString, domain) as? NSNumber else { return -1 }
    return value.int32Value
}

/// Lower other sound while you talk (Ducking.swift).
@_cdecl("notch_set_ducking")
public func notch_set_ducking(_ on: Bool) {
    DispatchQueue.main.async {
        Ducking.enabled = on
        if !on { Ducking.restore() }
    }
}

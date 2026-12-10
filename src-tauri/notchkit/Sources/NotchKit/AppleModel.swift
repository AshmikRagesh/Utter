// Smart formatting with Apple's on-device language model (macOS 26 with
// Apple Intelligence on): nothing to download, and it runs on the Neural
// Engine, leaving the CPU to speech recognition. formatter.rs uses it when
// it's there, and its own small model otherwise.

import Foundation
#if canImport(FoundationModels)
import FoundationModels
#endif

/// Apple's model is on this Mac and ready.
@_cdecl("notch_apple_model_available")
public func notch_apple_model_available() -> Bool {
    #if canImport(FoundationModels)
    if #available(macOS 26.0, *) {
        return SystemLanguageModel.default.isAvailable
    }
    #endif
    return false
}

/// Loads the model ahead of a dictation, so the first rewrite is quick.
@_cdecl("notch_apple_model_prewarm")
public func notch_apple_model_prewarm(_ instructions: UnsafePointer<CChar>) {
    #if canImport(FoundationModels)
    if #available(macOS 26.0, *) {
        LanguageModelSession(instructions: String(cString: instructions)).prewarm()
    }
    #endif
}

/// Rewrites `prompt` following `instructions`. Blocks the calling thread
/// (never the main one) for at most `timeoutMs`; returns nil on timeout or
/// failure. Free the result with notch_free_string.
@_cdecl("notch_apple_model_respond")
public func notch_apple_model_respond(
    _ instructions: UnsafePointer<CChar>, _ prompt: UnsafePointer<CChar>, _ timeoutMs: Int32
) -> UnsafeMutablePointer<CChar>? {
    #if canImport(FoundationModels)
    if #available(macOS 26.0, *) {
        let instructions = String(cString: instructions)
        let prompt = String(cString: prompt)
        final class Box: @unchecked Sendable { var text: String? }
        let box = Box()
        let done = DispatchSemaphore(value: 0)
        let task = Task.detached {
            defer { done.signal() }
            do {
                let session = LanguageModelSession(instructions: instructions)
                let options = GenerationOptions(sampling: .greedy, temperature: 0)
                box.text = try await session.respond(to: prompt, options: options).content
            } catch {
                NSLog("Utter: Apple model: \(error)")
            }
        }
        if done.wait(timeout: .now() + .milliseconds(Int(timeoutMs))) == .timedOut {
            task.cancel()
            return nil
        }
        return box.text.flatMap { strdup($0) }
    }
    #endif
    return nil
}

@_cdecl("notch_free_string")
public func notch_free_string(_ text: UnsafeMutablePointer<CChar>?) {
    free(text)
}

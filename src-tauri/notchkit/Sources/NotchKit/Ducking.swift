import AudioToolbox
import CoreAudio
import Foundation

/// Lowers other sound (music, videos) while you talk, and brings it back
/// when you stop: the mic hears you instead of the speakers, and you aren't
/// talking over your own music. The volume you had is saved first, so it
/// comes back even if Utter quits mid-dictation.
enum Ducking {
    static var enabled = true
    /// Other sound goes down to this share of what it was.
    static let level: Float32 = 0.2
    private static let savedKey = "utter.duckedFrom"
    private static var timer: Timer?

    static func duck() {
        guard enabled, UserDefaults.standard.object(forKey: savedKey) == nil,
              let device = outputDevice(), let volume = volume(of: device), volume > 0.05 else { return }
        UserDefaults.standard.set(volume, forKey: savedKey)
        UserDefaults.standard.set(Int(device), forKey: savedKey + ".device")
        fade(device, from: volume, to: volume * level, over: 0.25)
    }

    static func restore() {
        guard let saved = UserDefaults.standard.object(forKey: savedKey) as? Float32 else { return }
        let device = AudioDeviceID(UserDefaults.standard.integer(forKey: savedKey + ".device"))
        UserDefaults.standard.removeObject(forKey: savedKey)
        UserDefaults.standard.removeObject(forKey: savedKey + ".device")
        // If you turned it up or down yourself meanwhile, leave yours.
        guard let now = volume(of: device), abs(now - saved * level) < 0.08 || now < saved * level else { return }
        fade(device, from: now, to: saved, over: 0.5)
    }

    /// At launch: a dictation that never finished (Utter quit) left it low.
    static func recover() {
        timer?.invalidate()
        guard let saved = UserDefaults.standard.object(forKey: savedKey) as? Float32 else { return }
        let device = AudioDeviceID(UserDefaults.standard.integer(forKey: savedKey + ".device"))
        UserDefaults.standard.removeObject(forKey: savedKey)
        UserDefaults.standard.removeObject(forKey: savedKey + ".device")
        setVolume(saved, of: device)
    }

    private static func fade(_ device: AudioDeviceID, from: Float32, to: Float32, over seconds: Double) {
        timer?.invalidate()
        let start = Date()
        timer = Timer.scheduledTimer(withTimeInterval: 1.0 / 30, repeats: true) { t in
            let p = Float32(min(1, Date().timeIntervalSince(start) / seconds))
            setVolume(from + (to - from) * p, of: device)
            if p >= 1 { t.invalidate() }
        }
    }

    private static var volumeAddress = AudioObjectPropertyAddress(
        mSelector: kAudioHardwareServiceDeviceProperty_VirtualMainVolume,
        mScope: kAudioDevicePropertyScopeOutput,
        mElement: kAudioObjectPropertyElementMain)

    private static func outputDevice() -> AudioDeviceID? {
        var address = AudioObjectPropertyAddress(
            mSelector: kAudioHardwarePropertyDefaultOutputDevice,
            mScope: kAudioObjectPropertyScopeGlobal,
            mElement: kAudioObjectPropertyElementMain)
        var device = AudioDeviceID(0)
        var size = UInt32(MemoryLayout<AudioDeviceID>.size)
        let status = AudioObjectGetPropertyData(AudioObjectID(kAudioObjectSystemObject), &address, 0, nil, &size, &device)
        return status == noErr && device != 0 ? device : nil
    }

    private static func volume(of device: AudioDeviceID) -> Float32? {
        guard AudioObjectHasProperty(device, &volumeAddress) else { return nil }
        var volume = Float32(0)
        var size = UInt32(MemoryLayout<Float32>.size)
        return AudioObjectGetPropertyData(device, &volumeAddress, 0, nil, &size, &volume) == noErr ? volume : nil
    }

    private static func setVolume(_ volume: Float32, of device: AudioDeviceID) {
        guard device != 0, AudioObjectHasProperty(device, &volumeAddress) else { return }
        var value = max(0, min(1, volume))
        AudioObjectSetPropertyData(device, &volumeAddress, 0, nil, UInt32(MemoryLayout<Float32>.size), &value)
    }
}

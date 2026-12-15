// The dictation state machine, the words the island says, and its exact
// size in every state. Everything here runs on the main thread.

import AppKit
import SwiftUI

enum Phase: Equatable {
    case idle, listening, writing, done, note, card
}

struct NotchMetrics: Equatable {
    /// Width of the camera notch (or a small gap on screens without one).
    var width: CGFloat
    /// Height of the band the island's top row lives in.
    var height: CGFloat
    var hasNotch: Bool
}

// MARK: - what the island says

struct Note: Equatable {
    enum Tone: Equatable { case plain, hint, warning, error, success }

    enum Action: Equatable {
        case microphoneSettings, openUtter
        var title: String {
            switch self {
            case .microphoneSettings: return "Open Settings"
            case .openUtter: return "Open Utter"
            }
        }
    }

    var text: String
    var symbol: String? = nil
    var tone: Tone = .plain
    var action: Action? = nil
    /// A key to show as a keycap after the text, like "⌘V".
    var keycap: String? = nil
}

extension Note {
    static var handsFreeHint: Note {
        let keys = KeyTap.shared
        guard let key = keys.handsFreeKey else {
            return Note(text: "Double-tap \(keys.talk.label) to talk hands-free", tone: .hint)
        }
        return Note(text: "\(key.kind == .modifier ? "Tap" : "Press") \(key.label) to talk hands-free", tone: .hint)
    }
    static var handsFreeOn: Note {
        let keys = KeyTap.shared
        let done = keys.handsFreeKey.map { "Press \($0.label)" } ?? "Tap \(keys.talk.label)"
        return Note(text: "Hands-free on. \(done) when you're done.", symbol: "lock.fill", tone: .hint)
    }
    static let cantHear = Note(text: "Can't hear you. Check your mic.", symbol: "mic.slash.fill", tone: .warning)
    static let nothingHeard = Note(text: "Didn't catch that. Try again.", symbol: "waveform.slash", tone: .warning)
    static let modelLoading = Note(text: "Getting ready. Try again in a few seconds.", symbol: "hourglass")
    static let modelMissing = Note(text: "Download the speech model to start.", symbol: "arrow.down.circle.fill", action: .openUtter)
    static let micAsk = Note(text: "Allow microphone access, then try again.", symbol: "mic.fill")
    static let micOff = Note(text: "Utter can't use your microphone.", symbol: "mic.slash.fill", tone: .error, action: .microphoneSettings)
    static let micFailed = Note(text: "Couldn't open your microphone. Try again.", symbol: "mic.slash.fill", tone: .error)
    static let transcriptionFailed = Note(text: "Couldn't turn that into text. Try again.", symbol: "exclamationmark.triangle.fill", tone: .warning)
    static let copied = Note(text: "Copied to clipboard", symbol: "doc.on.clipboard.fill", keycap: "⌘V")
}

// MARK: - sizes

/// The island's design tokens, in points.
enum Island {
    static let wing: CGFloat = 80            // each side of the notch while listening
    static let wingInset: CGFloat = 16       // content inset from the outer edge
    static let drop: CGFloat = 6             // how far the island hangs below the notch when done
    static let waveRow: CGFloat = 38         // the full-width voice wave under the notch
    static let waveInset: CGFloat = 18       // wave inset from the island's sides
    static let shoulder: CGFloat = 6         // outward flare where it meets the screen edge
    static let compactRadius: CGFloat = 16
    static let noteRadius: CGFloat = 20
    static let cardRadius: CGFloat = 26
    static let notePadding: CGFloat = 16
    static let maxNoteWidth: CGFloat = 440
    static let cardWidth: CGFloat = 420
    static let cardPadding: CGFloat = 20
    static let cardTextInset: CGFloat = 12   // padding inside the panel that holds your words
    static let bodyLineSpacing: CGFloat = 4
    static let maxBodyLines: CGFloat = 6
    static let liveWidth: CGFloat = 440       // the widest the island grows for your words
    static let livePadding: CGFloat = 20
    static let liveLines: CGFloat = 2         // your words show as captions, at most this many lines
    static let liveLineSpacing: CGFloat = 3
    static let cantHearAfter: TimeInterval = 6  // quiet this long while listening: "Can't hear you"
    static let liveWordRate: Double = 8       // words a second: a little faster than speech
    static let liveCatchUp: Double = 0.45      // seconds to show whatever has arrived
    static let liveGap: CGFloat = 6           // between the voice wave and your words
    static let liveOpacity: Double = 0.92     // words written down for good
    static let liveUnsureOpacity: Double = 0.5  // the preview, which may still change
    static let liveTracking: CGFloat = 0
    /// Most words drawn at once (you can scroll back this far).
    static let liveKeepWords = 160
    static var liveLineHeight: CGFloat {
        Measure.text("Ag", font: liveFont, maxWidth: 1000).height + liveLineSpacing
    }

    static let noteFont = NSFont.systemFont(ofSize: 13, weight: .medium)
    static let hintFont = NSFont.systemFont(ofSize: 12, weight: .medium)
    static let actionFont = NSFont.systemFont(ofSize: 12, weight: .semibold)
    static let keycapFont = NSFont.systemFont(ofSize: 11.5, weight: .semibold)
    static let bodyFont = NSFont.systemFont(ofSize: 15)
    static let liveFont = NSFont.systemFont(ofSize: 14, weight: .medium)
}

struct IslandLayout: Equatable {
    var size: CGSize
    var radius: CGFloat
    var shoulder: CGFloat
}

struct NoteRow: Equatable {
    var textWidth: CGFloat
    var width: CGFloat
    var height: CGFloat
}

enum Measure {
    static func text(_ string: String, font: NSFont, maxWidth: CGFloat, lineSpacing: CGFloat = 0) -> CGSize {
        let style = NSMutableParagraphStyle()
        style.lineSpacing = lineSpacing
        let rect = (string as NSString).boundingRect(
            with: CGSize(width: maxWidth, height: .greatestFiniteMagnitude),
            options: [.usesLineFragmentOrigin, .usesFontLeading],
            attributes: [.font: font, .paragraphStyle: style]
        )
        return CGSize(width: ceil(rect.width) + 2, height: ceil(rect.height))
    }
}

// MARK: - motion

enum Motion {
    static var reduced: Bool { NSWorkspace.shared.accessibilityDisplayShouldReduceMotion }
    /// Growing out of the notch: quick, with a little liquid overshoot.
    static var open: Animation { reduced ? .easeOut(duration: 0.2) : .spring(response: 0.46, dampingFraction: 0.74) }
    /// Changing shape while already open.
    static var morph: Animation { reduced ? .easeInOut(duration: 0.2) : .spring(response: 0.42, dampingFraction: 0.84) }
    /// Tucking back into the notch: no bounce.
    static var close: Animation { reduced ? .easeIn(duration: 0.16) : .spring(response: 0.38, dampingFraction: 0.94) }
}

/// Mic loudness, read every frame by the waveform. Kept out of `Controller`
/// so 60 updates a second don't re-render the whole island.
final class LevelMeter {
    static let shared = LevelMeter()
    var level: CGFloat = 0
}

// MARK: - controller

final class Controller: ObservableObject {
    static let shared = Controller()

    @Published private(set) var phase: Phase = .idle {
        didSet {
            guard UserDefaults.standard.string(forKey: "utter.preview") == nil else { return }
            if phase == .listening && oldValue != .listening { Ducking.duck() }
            if phase != .listening && oldValue == .listening { Ducking.restore() }
        }
    }
    @Published private(set) var note: Note?
    @Published private(set) var locked = false
    @Published private(set) var appIcon: NSImage?
    @Published private(set) var cardText = ""
    /// Your words so far while you talk (and while Utter finishes writing).
    @Published private(set) var liveText = ""
    /// How many words of `liveText` are written down for good; the rest is
    /// the preview, which may still change.
    @Published private(set) var liveSure = 0
    /// How far the live line is scrolled back from its end, in points.
    @Published private(set) var liveScroll: CGFloat = 0
    /// Letters of `liveText` typed out so far (see `LiveTextView`).
    @Published var liveTyped: Double = 0
    @Published private(set) var hoveringLive = false
    /// You clicked the live line: when the text comes, open it in Utter.
    private var openAfterResult = false
    /// When this dictation started and stopped, for the timer beside the notch.
    @Published private(set) var talkStarted: Date?
    @Published private(set) var talkEnded: Date?
    @Published private(set) var visible = false
    @Published private(set) var shakes: CGFloat = 0
    @Published var metrics = NotchMetrics(width: 8, height: 30, hasNotch: false)

    var holdDelay: TimeInterval = 0.25
    private(set) var armed = false

    private var micOpen = false
    private var startSoundPending = false
    private var pendingProblem: Note?
    private var panel: IslandPanel?
    private var quietSince: Date?
    private var hovering = false
    private var hintWork: DispatchWorkItem?
    private var noteWork: DispatchWorkItem?
    private var closeWork: DispatchWorkItem?
    private var hideWork: DispatchWorkItem?

    var capturesEscape: Bool { armed || phase == .listening || phase == .card }

    private var usedHandsFree: Bool {
        get { UserDefaults.standard.bool(forKey: "utter.usedHandsFree") }
        set { UserDefaults.standard.set(newValue, forKey: "utter.usedHandsFree") }
    }

    private var hintsShown: Int {
        get { UserDefaults.standard.integer(forKey: "utter.hintsShown") }
        set { UserDefaults.standard.set(newValue, forKey: "utter.hintsShown") }
    }

    func setUp() {
        guard panel == nil else { return }
        let panel = IslandPanel(controller: self)
        self.panel = panel
        panel.place()
        panel.orderFrontRegardless()
        NotificationCenter.default.addObserver(
            forName: NSApplication.didChangeScreenParametersNotification, object: nil, queue: .main
        ) { [weak self] _ in self?.panel?.place() }
        // Dictation is the whole point of the app, so ask for the mic up front
        // rather than on the first (then lost) attempt.
        Microphone.request()

        // Design preview: `defaults write app.utter.desktop utter.preview card`
        // (or listening, live, writing, done, note), then launch Utter.
        if let state = UserDefaults.standard.string(forKey: "utter.preview") {
            DispatchQueue.main.asyncAfter(deadline: .now() + 1) { self.preview(state) }
        }
    }

    private func after(_ seconds: TimeInterval, _ block: @escaping () -> Void) -> DispatchWorkItem {
        let work = DispatchWorkItem(block: block)
        DispatchQueue.main.asyncAfter(deadline: .now() + seconds, execute: work)
        return work
    }

    private func cancelTimers() {
        [hintWork, noteWork, closeWork, hideWork].forEach { $0?.cancel() }
        stopWatchingFocus()
    }

    // MARK: geometry

    var layout: IslandLayout {
        let band = metrics.height
        let compact = metrics.width + 2 * Island.wing
        switch phase {
        case .idle:
            // Tucked away: exactly the notch, or a sliver above the screen.
            return metrics.hasNotch
                ? IslandLayout(size: CGSize(width: metrics.width, height: band), radius: 8, shoulder: 0)
                : IslandLayout(size: CGSize(width: compact * 0.5, height: 0), radius: 0, shoulder: 0)
        case .listening, .writing, .done:
            let top = band + (phase == .done ? Island.drop : Island.waveRow)
            guard let note else {
                if showsLiveText {
                    let width = liveWidth(compact: compact)
                    return IslandLayout(size: CGSize(width: width, height: top + Island.liveGap + liveBoxHeight(width: width) + 12),
                                        radius: Island.noteRadius, shoulder: Island.shoulder)
                }
                return IslandLayout(size: CGSize(width: compact, height: top), radius: Island.compactRadius, shoulder: Island.shoulder)
            }
            let row = noteRow(note)
            return IslandLayout(
                size: CGSize(width: max(compact, row.width), height: top + 2 + row.height + 12),
                radius: Island.noteRadius, shoulder: Island.shoulder)
        case .note:
            let row = noteRow(note ?? .nothingHeard)
            return IslandLayout(
                size: CGSize(width: max(compact, row.width), height: band + 2 + row.height + 13),
                radius: Island.noteRadius, shoulder: Island.shoulder)
        case .card:
            // Matches CardView: title, hint, your words in a panel, buttons.
            let height = band + 10 + 17 + 2 + 15 + 12 + (2 * Island.cardTextInset + cardBodyHeight) + 14 + 30 + 18
            return IslandLayout(size: CGSize(width: Island.cardWidth, height: height),
                                radius: Island.cardRadius, shoulder: Island.shoulder)
        }
    }

    /// Where the island is inside the panel, for hit-testing clicks.
    var islandRect: CGRect {
        let size = layout.size
        return CGRect(x: (IslandPanel.size.width - size.width) / 2, y: 0, width: size.width, height: size.height)
    }

    func noteRow(_ note: Note) -> NoteRow {
        let font = note.tone == .hint ? Island.hintFont : Island.noteFont
        let symbol: CGFloat = note.symbol == nil ? 0 : 16 + 7
        let action: CGFloat = note.action.map { Measure.text($0.title, font: Island.actionFont, maxWidth: 200).width + 24 + 10 } ?? 0
        let keycap: CGFloat = note.keycap.map { Measure.text($0, font: Island.keycapFont, maxWidth: 100).width + 12 + 8 } ?? 0
        let available = Island.maxNoteWidth - 2 * Island.notePadding - symbol - action - keycap
        let text = Measure.text(note.text, font: font, maxWidth: available)
        let height = max(text.height, note.action == nil ? 16 : 26)
        return NoteRow(textWidth: text.width, width: 2 * Island.notePadding + symbol + text.width + action + keycap, height: height)
    }

    var showsLiveText: Bool { !liveText.isEmpty && (phase == .listening || phase == .writing) }

    /// The island widens with your first words (they stay centered), up to
    /// `Island.liveWidth`; after that the line scrolls instead.
    func liveWidth(compact: CGFloat) -> CGFloat {
        let text = Measure.text(liveText, font: Island.liveFont, maxWidth: .greatestFiniteMagnitude).width
        return min(max(compact, text + 2 * Island.livePadding), max(compact, Island.liveWidth))
    }

    /// One line while your words fit on one, then two: older lines slide up.
    func liveBoxHeight(width: CGFloat) -> CGFloat {
        let lines = liveTextHeight(width: width) > Island.liveLineHeight * 1.5 ? Island.liveLines : 1
        return lines * Island.liveLineHeight
    }

    /// How tall all of your words are, wrapped to the island.
    func liveTextHeight(width: CGFloat) -> CGFloat {
        let words = liveText.split(separator: " ").suffix(Island.liveKeepWords).joined(separator: " ")
        return Measure.text(words, font: Island.liveFont, maxWidth: width - 2 * Island.livePadding,
                            lineSpacing: Island.liveLineSpacing).height + Island.liveLineSpacing
    }

    var cardBodyHeight: CGFloat {
        let width = Island.cardWidth - 2 * Island.cardPadding - 2 * Island.cardTextInset
        let measured = Measure.text(cardText, font: Island.bodyFont, maxWidth: width, lineSpacing: Island.bodyLineSpacing).height + 2
        let line = NSLayoutManager().defaultLineHeight(for: Island.bodyFont) + Island.bodyLineSpacing
        return min(measured, line * Island.maxBodyLines)
    }

    // MARK: driven by the keyboard

    /// The talk key went down: open the mic quietly, show nothing yet.
    func arm() {
        guard !armed, phase != .listening, phase != .writing else { return }
        armed = true
        pendingProblem = nil
        let app = NSWorkspace.shared.frontmostApplication
        appIcon = app?.icon
        if let pid = app?.processIdentifier { Focus.enableAccessibility(for: pid) }
        if Microphone.allowed {
            micOpen = true
            Bridge.start?()
        }
    }

    /// It was a tap, a typed "b" or a shortcut: close the mic and throw the audio away.
    func disarm() {
        guard armed, phase != .listening else { return }
        armed = false
        pendingProblem = nil
        closeMic(transcribe: false)
    }

    private func closeMic(transcribe: Bool) {
        guard micOpen else { return }
        micOpen = false
        Bridge.stop?(transcribe)
    }

    /// `sound: false` holds the start sound back until it's clear this is
    /// dictation (a quick tap of a modifier might not be); see `confirmListening`.
    func beginListening(handsFree: Bool, sound: Bool = true) {
        if !armed { arm() }
        guard armed else { return }
        if let problem = pendingProblem ?? microphoneProblem() {
            pendingProblem = nil
            armed = false
            closeMic(transcribe: false)
            show(problem)
            return
        }

        cancelTimers()
        quietSince = nil
        LevelMeter.shared.level = 0
        panel?.setInteractive(false)
        panel?.place()
        visible = true
        liveText = ""; liveSure = 0; liveScroll = 0; liveTyped = 0; hoveringLive = false; openAfterResult = false
        withAnimation(phase == .idle ? Motion.open : Motion.morph) {
            note = handsFree ? .handsFreeOn : nil
            locked = handsFree
            phase = .listening
            talkStarted = Date()
            talkEnded = nil
        }
        if sound { Sounds.shared.play(.start) }
        startSoundPending = !sound
        log("listening\(handsFree ? " (hands-free)" : "")")

        if handsFree {
            usedHandsFree = true
            clear(.handsFreeOn, after: 2.2)
        } else if !usedHandsFree, hintsShown < 3 {
            hintWork = after(1.2) { [weak self] in
                guard let self, self.phase == .listening, !self.locked, self.note == nil, self.liveText.isEmpty else { return }
                self.hintsShown += 1
                withAnimation(Motion.morph) { self.note = .handsFreeHint }
                self.clear(.handsFreeHint, after: 3.5)
            }
        }
    }

    /// The key was held long enough, or double-tapped: play the start sound
    /// that `beginListening(sound: false)` held back.
    func confirmListening() {
        guard phase == .listening, startSoundPending else { return }
        startSoundPending = false
        Sounds.shared.play(.start)
    }

    /// Already listening from the first tap; the second tap locks it on.
    func goHandsFree() {
        guard phase == .listening, !locked else { return }
        confirmListening()
        hintWork?.cancel()
        withAnimation(Motion.morph) {
            locked = true
            note = .handsFreeOn
        }
        usedHandsFree = true
        log("hands-free")
        clear(.handsFreeOn, after: 2.2)
    }

    private func microphoneProblem() -> Note? {
        switch Microphone.status {
        case .authorized: return nil
        case .notDetermined:
            Microphone.request()
            return .micAsk
        default:
            return .micOff
        }
    }

    func finish() {
        guard phase == .listening else { return }
        armed = false
        cancelTimers()
        Sounds.shared.play(.stop)
        talkEnded = Date()
        withAnimation(Motion.morph) {
            note = nil
            locked = false
            phase = .writing
        }
        log("writing")
        closeMic(transcribe: true)
    }

    /// Esc, or a press that turned out not to be dictation. `quietly` skips
    /// the stop sound (a lone tap or a shortcut shouldn't make noise).
    func cancel(quietly: Bool = false) {
        if phase == .card { dismissCard(); return }
        guard armed || phase == .listening else { return }
        let wasVisible = phase == .listening
        armed = false
        pendingProblem = nil
        closeMic(transcribe: false)
        log(quietly ? "dismissed" : "cancelled")
        if wasVisible {
            if !quietly && !startSoundPending { Sounds.shared.play(.stop) }
            startSoundPending = false
            close()
        }
    }

    // MARK: driven by Rust

    func receiveLevel(_ value: CGFloat) {
        let meter = LevelMeter.shared
        meter.level += (value - meter.level) * (value > meter.level ? 0.5 : 0.18)
        guard phase == .listening else { return }
        if meter.level < 0.1 {
            if quietSince == nil { quietSince = Date() }
            // Only after a real silence: people pause to think. Once your
            // words are showing, the mic clearly works: a pause keeps them.
            if let since = quietSince, Date().timeIntervalSince(since) > Island.cantHearAfter,
               liveText.isEmpty, note == nil || note == .handsFreeHint {
                withAnimation(Motion.morph) { note = .cantHear }
            }
        } else {
            quietSince = nil
            if note == .cantHear { withAnimation(Motion.morph) { note = nil } }
        }
    }

    /// `text` is the words written down for good, a unit separator (U+1F),
    /// then the preview that may still change.
    func receiveLive(_ text: String) {
        guard phase == .listening || phase == .writing else { return }
        let parts = text.split(separator: "\u{1F}", maxSplits: 1, omittingEmptySubsequences: false).map(String.init)
        let sure = parts.first ?? "", unsure = parts.count > 1 ? parts[1] : ""
        let text = [sure, unsure].filter { !$0.isEmpty }.joined(separator: " ")
        let first = liveText.isEmpty && !text.isEmpty
        withAnimation(Motion.morph) {
            liveText = text
            liveSure = sure.split(separator: " ").count
            // Your words take the place of passing hints.
            if note == .handsFreeHint || note == .handsFreeOn || note == .cantHear { note = nil }
        }
        // The line can be scrolled and clicked.
        if first { panel?.setInteractive(true) }
    }

    func receiveResult(_ text: String) {
        guard phase == .writing else {
            log("result ignored (island was \(phase))")
            return
        }
        if text.isEmpty {
            openAfterResult = false
            show(.nothingHeard)
            return
        }
        if openAfterResult {
            openAfterResult = false
            // It's in Utter's history already; keep it on the clipboard too.
            NSPasteboard.general.clearContents()
            NSPasteboard.general.setString(text, forType: .string)
            close()
            Controller.openMainWindow()
            return
        }
        let focus = Focus.editableFocus()
        log("result: \(text.count) chars, text field: \(focus.map { $0 ? "yes" : "no" } ?? "can't tell") (\(Focus.lastReason))")
        if focus == false {
            openCard(text)
        } else {
            // If we couldn't tell, keep the text on the clipboard too, so ⌘V
            // still works if the paste went nowhere.
            Paster.paste(Focus.spaced(text), keep: focus == nil)
            withAnimation(Motion.morph) { phase = .done }
            autoClose(after: 0.9)
        }
    }

    func receiveProblem(_ problem: Problem) {
        let note: Note
        switch problem {
        case .modelLoading: note = .modelLoading
        case .modelMissing: note = .modelMissing
        case .microphone: note = Microphone.allowed ? .micFailed : .micOff
        case .transcription: note = .transcriptionFailed
        }
        if problem == .microphone || problem == .modelLoading || problem == .modelMissing { micOpen = false }
        if phase == .listening || phase == .writing {
            armed = false
            show(note)
        } else if armed {
            // The key is down but might still turn out to be a tap or a
            // shortcut; only explain the problem if it becomes a hold.
            pendingProblem = note
        } else {
            log("problem while idle: \(problem)")
        }
    }

    // MARK: notes

    private func show(_ note: Note) {
        log("note: \(note.text)")
        cancelTimers()
        panel?.place()
        visible = true
        withAnimation(phase == .idle ? Motion.open : Motion.morph) {
            self.note = note
            locked = false
            phase = .note
        }
        if note.tone == .error && !Motion.reduced {
            withAnimation(.linear(duration: 0.42)) { shakes += 1 }
        }
        if note.action != nil {
            panel?.setInteractive(true)
            autoClose(after: 5)
        } else {
            panel?.setInteractive(false)
            autoClose(after: 2.2)
        }
    }

    /// Clears a passing note while listening, if it's still the one showing.
    private func clear(_ which: Note, after seconds: TimeInterval) {
        noteWork?.cancel()
        noteWork = after(seconds) { [weak self] in
            guard let self, self.phase == .listening, self.note == which else { return }
            withAnimation(Motion.morph) { self.note = nil }
        }
    }

    func perform(_ action: Note.Action) {
        log("note action: \(action.title)")
        switch action {
        case .microphoneSettings: Microphone.openSettings()
        case .openUtter: Controller.openMainWindow()
        }
        close()
    }

    static func openMainWindow() {
        NSApp.activate(ignoringOtherApps: true)
        for window in NSApp.windows where window.title == "Utter" {
            window.makeKeyAndOrderFront(nil)
        }
    }

    // MARK: closing

    /// Close after a pause, but never while the pointer is over the island.
    private func autoClose(after seconds: TimeInterval) {
        closeWork?.cancel()
        closeWork = after(seconds) { [weak self] in
            guard let self else { return }
            if self.hovering { self.autoClose(after: 1.2) } else { self.close() }
        }
    }

    func close() {
        cancelTimers()
        panel?.setInteractive(false)
        withAnimation(Motion.close) {
            phase = .idle
            note = nil
            locked = false
            liveText = ""; liveSure = 0; liveScroll = 0; liveTyped = 0; hoveringLive = false
        }
        hideWork = after(0.6) { [weak self] in
            guard let self, self.phase == .idle else { return }
            self.visible = false
        }
    }

    func setHovering(_ inside: Bool) {
        hovering = inside
        let live = inside && showsLiveText
        if live != hoveringLive { withAnimation(.easeOut(duration: 0.15)) { hoveringLive = live } }
    }

    /// Scrolling over your words reads back through the earlier lines.
    func scrollLive(_ delta: CGFloat) {
        guard showsLiveText else { return }
        let width = layout.size.width
        let overflow = max(0, liveTextHeight(width: width) - liveBoxHeight(width: width))
        liveScroll = min(overflow, max(0, liveScroll + delta))
    }

    /// Clicking the live line: stop (if still listening) and show the text in
    /// Utter instead of pasting it.
    func openFromLive() {
        guard phase == .listening || phase == .writing else { return }
        log("live text clicked: stop and open Utter")
        openAfterResult = true
        if phase == .listening { finish() }
    }

    // MARK: the no-text-field card

    private func openCard(_ text: String) {
        cardText = text
        withAnimation(Motion.morph) {
            note = nil
            phase = .card
        }
        panel?.setInteractive(true)
        autoClose(after: 25)
        watchFocus()
    }

    // While the card is open, clicking into any text field pastes it there.
    private var focusTimer: Timer?
    private var accessibleApp: pid_t = 0

    private func watchFocus() {
        stopWatchingFocus()
        focusTimer = Timer.scheduledTimer(withTimeInterval: 0.2, repeats: true) { [weak self] _ in
            guard let self, self.phase == .card else { self?.stopWatchingFocus(); return }
            if let app = NSWorkspace.shared.frontmostApplication, app.processIdentifier != self.accessibleApp {
                self.accessibleApp = app.processIdentifier
                Focus.enableAccessibility(for: app.processIdentifier)
            }
            guard Focus.editableFocus() == true else { return }
            log("text field clicked while the card was open (\(Focus.lastReason)): pasting")
            self.pasteFromCard()
        }
    }

    private func stopWatchingFocus() {
        focusTimer?.invalidate()
        focusTimer = nil
    }

    private func pasteFromCard() {
        cancelTimers()
        panel?.setInteractive(false)
        Paster.paste(Focus.spaced(cardText))
        appIcon = NSWorkspace.shared.frontmostApplication?.icon
        withAnimation(Motion.morph) { phase = .done }
        autoClose(after: 0.9)
    }

    func copyCard() {
        guard phase == .card else { return }
        let pasteboard = NSPasteboard.general
        pasteboard.clearContents()
        pasteboard.setString(cardText, forType: .string)
        log("copied from card")
        show(.copied)
    }

    func dismissCard() {
        guard phase == .card else { return }
        close()
    }
}

// MARK: - design preview

extension Controller {
    /// Shows one state on screen for 20 seconds with made-up content, without
    /// touching the mic, the keyboard or other apps. For tuning the visuals.
    func preview(_ state: String) {
        log("preview: \(state)")
        appIcon = NSWorkspace.shared.icon(forFile: "/System/Applications/TextEdit.app")
        cardText = "Remind me to call the bank tomorrow morning, and ask them about the international transfer fees."
        panel?.place()
        visible = true
        let start = Date()
        talkStarted = start.addingTimeInterval(-4)
        talkEnded = state == "writing" ? start : nil
        let voice = Timer.scheduledTimer(withTimeInterval: 1.0 / 60, repeats: true) { timer in
            let t = Date().timeIntervalSince(start)
            if t > 20 { timer.invalidate(); return }
            let syllables = max(0, sin(t * 7.3) * sin(t * 2.1 + 1))
            self.receiveLevel(CGFloat(0.3 + 0.55 * syllables + 0.1 * Double.random(in: 0...1)))
        }
        withAnimation(Motion.open) {
            switch state {
            case "writing": phase = .writing
            case "done": phase = .done
            case "card": phase = .card
            case "note": phase = .note; note = .micOff
            case "copied": phase = .note; note = .copied
            default: phase = .listening
            }
        }
        if state == "live" {
            locked = true   // shows the hands-free pill too
            // Words arrive the way dictation sends them: a few at a time,
            // every half second.
            let words = ("So I was thinking we could move the design review to Thursday afternoon, "
                + "and also book a bigger room because the whole team is coming this time, "
                + "and can you send the agenda to everyone before lunch.").split(separator: " ")
            // Over and over (with a pause between), so the start is easy to watch.
            var shown = 0
            Timer.scheduledTimer(withTimeInterval: 0.5, repeats: true) { timer in
                guard self.phase == .listening else { timer.invalidate(); return }
                shown += Int.random(in: 2...4)
                if shown > words.count + 3 { shown = 0 }
                // The last few words are the preview, still unsure.
                let said = words.prefix(min(shown, words.count))
                self.receiveLive(said.dropLast(3).joined(separator: " ") + "\u{1F}" + said.suffix(3).joined(separator: " "))
            }
        }
        // For the README's pictures: `defaults write app.utter.desktop
        // utter.snapshot /some/file.png` saves the island once it's settled.
        // Utter draws its own window here, so this needs no screen recording.
        if let path = UserDefaults.standard.string(forKey: "utter.snapshot") {
            DispatchQueue.main.asyncAfter(deadline: .now() + (state == "live" ? 6 : 2.5)) { [weak self] in
                guard let view = self?.panel?.contentView,
                      let rep = view.bitmapImageRepForCachingDisplay(in: view.bounds) else { return }
                view.cacheDisplay(in: view.bounds, to: rep)
                try? rep.representation(using: .png, properties: [:])?.write(to: URL(fileURLWithPath: path))
                log("preview: saved \(path)")
            }
        }
        closeWork = after(20) { [weak self] in
            voice.invalidate()
            self?.close()
        }
    }
}

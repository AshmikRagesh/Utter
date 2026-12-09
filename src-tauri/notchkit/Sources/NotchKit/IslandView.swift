// The island: one black shape that grows out of the notch, sized exactly by
// `Controller.layout`, plus what's drawn inside it.

import AppKit
import SwiftUI

struct IslandView: View {
    @ObservedObject var controller: Controller

    var body: some View {
        let layout = controller.layout
        ZStack(alignment: .top) {
            IslandShape(radius: layout.radius, shoulder: layout.shoulder)
                .fill(Color.black)
                .frame(width: layout.size.width + 2 * layout.shoulder, height: layout.size.height)
            content
                .frame(width: layout.size.width, height: layout.size.height, alignment: .top)
                .clipShape(IslandShape(radius: layout.radius, shoulder: 0))
        }
        .modifier(Shake(amount: controller.shakes))
        .opacity(controller.visible ? 1 : 0)
        .frame(width: IslandPanel.size.width, height: IslandPanel.size.height, alignment: .top)
        .environment(\.colorScheme, .dark)
    }

    private var phase: Phase { controller.phase }
    private var showsWings: Bool { phase == .listening || phase == .writing || phase == .done }
    private var showsWave: Bool { phase == .listening || phase == .writing }

    private var content: some View {
        VStack(spacing: 0) {
            band.frame(height: controller.metrics.height + (phase == .done ? Island.drop : 0))
            if showsWave {
                VoiceWave(processing: phase == .writing,
                          width: controller.layout.size.width - 2 * Island.waveInset)
                    .frame(height: Island.waveRow)
                    .transition(.bloom)
            }
            if phase == .card {
                CardView(controller: controller).transition(.bloom)
            } else if controller.note == nil && controller.showsLiveText {
                LiveTextView(text: controller.liveText, sure: controller.liveSure,
                             width: controller.layout.size.width,
                             box: controller.liveBoxHeight(width: controller.layout.size.width),
                             scroll: controller.liveScroll, hovering: controller.hoveringLive,
                             typed: $controller.liveTyped, open: controller.openFromLive)
                    .padding(.top, Island.liveGap)
                    .transition(.bloom)
            } else if let note = controller.note {
                NoteRowView(note: note, row: controller.noteRow(note)) { controller.perform($0) }
                    .padding(.top, 2)
                    .id(note.text)
                    .transition(.bloom)
            }
        }
    }

    /// The top row, level with the notch: where the text will go on the left,
    /// what Utter is doing on the right.
    private var band: some View {
        HStack(spacing: 0) {
            ZStack(alignment: .leading) {
                if showsWings {
                    AppBadge(icon: controller.appIcon).transition(.bloom)
                }
            }
            .padding(.leading, Island.wingInset)
            .frame(width: Island.wing, alignment: .leading)

            Spacer(minLength: 0)

            ZStack(alignment: .trailing) {
                if phase == .done {
                    DoneMark().transition(.pop)
                } else if showsWings {
                    TalkTimer(started: controller.talkStarted, ended: controller.talkEnded,
                              live: phase == .listening, locked: controller.locked)
                        .transition(.bloom)
                }
            }
            .padding(.trailing, Island.wingInset + 1)
            .frame(width: Island.wing, alignment: .trailing)
        }
    }
}

/// Your words as you say them, as captions: they wrap at whole words onto
/// at most two lines, the newest at the bottom, and older lines slide up and
/// fade out under the top edge. Words arrive in bursts (a preview every
/// second, a few words at a time), so each word fades in on its own at an
/// easy pace, never a letter at a time. Words written down for good are
/// bright; the preview after them, which may still change, is dimmer.
///
/// Scroll to read back; click to stop and open the dictation in Utter.
struct LiveTextView: View {
    let text: String
    /// How many words of `text` are written down for good.
    let sure: Int
    let width: CGFloat
    /// The height your words show in (one or two lines).
    let box: CGFloat
    /// How far you've scrolled back up from the newest line, in points.
    let scroll: CGFloat
    let hovering: Bool
    /// How many words have been shown so far, kept by the controller so the
    /// captions never start over if the view is rebuilt (a note came and went).
    @Binding var typed: Double
    let open: () -> Void
    /// Showing words is a function of time: `from` words were showing at
    /// `since`, and more appear at `rate` words a second from there.
    @State private var typing = Typing()

    struct Typing {
        var from: Double = 0
        var since = Date()
        var rate: Double = Island.liveWordRate
        func shown(at now: Date, of total: Int) -> Double {
            min(Double(total), from + rate * max(0, now.timeIntervalSince(since)))
        }
    }

    private var words: [Substring] { text.split(separator: " ") }

    var body: some View {
        let words = self.words
        let available = width - 2 * Island.livePadding
        let skipped = max(0, words.count - Island.liveKeepWords)
        TimelineView(.animation(paused: typing.shown(at: Date(), of: words.count) >= Double(words.count))) { context in
            let shown = typing.shown(at: context.date, of: words.count)
            let count = Int(shown.rounded(.up))
            let arriving = shown - Double(Int(shown))   // how far in the newest word has faded
            let overflow = max(0, measured(words[skipped..<max(skipped, count)], width: available) - box)
            let back = min(scroll, overflow)
            captions(words, from: skipped, count: count, arriving: arriving)
                .font(Font(Island.liveFont))
                .lineSpacing(Island.liveLineSpacing)
                .multilineTextAlignment(box > Island.liveLineHeight * 1.5 ? .leading : .center)
                .frame(width: available, alignment: box > Island.liveLineHeight * 1.5 ? .leading : .center)
                .fixedSize(horizontal: false, vertical: true)
                .offset(y: back)
                .frame(width: available, height: box, alignment: .bottom)
                .mask(
                    LinearGradient(stops: [
                        .init(color: .black.opacity(overflow - back > 1 ? 0 : 1), location: 0),
                        .init(color: .black, location: overflow - back > 1 ? 0.42 : 0),
                        .init(color: .black, location: back > 1 ? 0.7 : 1),
                        .init(color: .black.opacity(back > 1 ? 0 : 1), location: 1),
                    ], startPoint: .top, endPoint: .bottom)
                )
        }
        .clipped()
        .transaction { $0.animation = nil }   // the words move it; nothing else should
        .frame(height: box)
        .animation(Motion.morph, value: box)
        .padding(.horizontal, Island.livePadding)
        .contentShape(Rectangle())
        .onTapGesture(perform: open)
        .help("Click to stop and open in Utter")
        .onAppear { start(from: min(typed, Double(words.count)), total: words.count) }
        .onDisappear { typed = typing.shown(at: Date(), of: words.count) }
        .onChange(of: text) { old, new in retype(from: old, to: new) }
    }

    /// The first `count` words (from `first` on), sure ones bright and the
    /// preview dim, the newest fading in.
    private func captions(_ words: [Substring], from first: Int, count: Int, arriving: Double) -> Text {
        var out = Text("")
        let lift = hovering ? 1.08 : 1
        for i in first..<min(count, words.count) {
            var opacity = (i < sure ? Island.liveOpacity : Island.liveUnsureOpacity) * lift
            if i == count - 1 && arriving > 0 { opacity *= arriving }
            out = out + Text((i == first ? "" : " ") + words[i]).foregroundColor(.white.opacity(min(1, opacity)))
        }
        return out
    }

    private func measured(_ words: ArraySlice<Substring>, width: CGFloat) -> CGFloat {
        Measure.text(words.joined(separator: " "), font: Island.liveFont, maxWidth: width,
                     lineSpacing: Island.liveLineSpacing).height + Island.liveLineSpacing
    }

    /// New words: what's showing stays showing. When you pause, the words so
    /// far are written down again for good and can come back slightly changed
    /// (a comma, a capital); those change in place instead of the captions
    /// starting over. Only words beyond what's shown fade in.
    private func retype(from old: String, to new: String) {
        let total = new.split(separator: " ").count
        let shown = min(typing.shown(at: Date(), of: old.split(separator: " ").count), Double(total))
        start(from: shown, total: total)
    }

    /// Show from `shown` words, at a pace that catches up in time.
    private func start(from shown: Double, total: Int) {
        typed = shown
        let left = Double(total) - shown
        typing = Typing(from: shown, since: Date(), rate: max(Island.liveWordRate, left / Island.liveCatchUp))
    }
}

// MARK: - shape

/// The island outline: flat top against the screen edge, rounded bottom
/// corners, and "shoulders" that flare outward at the top so it melts into
/// the edge the way the notch does.
struct IslandShape: Shape {
    var radius: CGFloat
    var shoulder: CGFloat

    var animatableData: AnimatablePair<CGFloat, CGFloat> {
        get { AnimatablePair(radius, shoulder) }
        set { radius = newValue.first; shoulder = newValue.second }
    }

    func path(in rect: CGRect) -> Path {
        let left = rect.minX + shoulder, right = rect.maxX - shoulder, bottom = rect.maxY
        guard bottom > 0.5, right - left > 1 else { return Path() }
        let r = max(0, min(radius, (right - left) / 2, bottom))
        let s = max(0, min(shoulder, bottom - r))
        var p = Path()
        p.move(to: CGPoint(x: rect.minX, y: 0))
        p.addQuadCurve(to: CGPoint(x: left, y: s), control: CGPoint(x: left, y: 0))
        p.addLine(to: CGPoint(x: left, y: bottom - r))
        p.addArc(tangent1End: CGPoint(x: left, y: bottom), tangent2End: CGPoint(x: left + r, y: bottom), radius: r)
        p.addLine(to: CGPoint(x: right - r, y: bottom))
        p.addArc(tangent1End: CGPoint(x: right, y: bottom), tangent2End: CGPoint(x: right, y: bottom - r), radius: r)
        p.addLine(to: CGPoint(x: right, y: s))
        p.addQuadCurve(to: CGPoint(x: rect.maxX, y: 0), control: CGPoint(x: right, y: 0))
        p.closeSubpath()
        return p
    }
}

// MARK: - band pieces

/// The app your words will land in.
struct AppBadge: View {
    let icon: NSImage?

    var body: some View {
        Group {
            if let icon {
                Image(nsImage: icon).resizable().interpolation(.high)
            } else {
                Image(systemName: "mic.fill")
                    .font(.system(size: 13, weight: .semibold))
                    .foregroundStyle(.white)
            }
        }
        .frame(width: 22, height: 22)
    }
}

/// How long you've been talking, beside the notch. A dot breathes while
/// the mic is open; the time stops when you let go. Hands-free, it becomes a
/// quiet gray pill with a lock for as long as it lasts, so you can tell at a
/// glance that Utter is still listening on its own.
struct TalkTimer: View {
    let started: Date?
    let ended: Date?
    let live: Bool
    let locked: Bool

    var body: some View {
        TimelineView(.periodic(from: .now, by: 0.25)) { context in
            let end = ended ?? context.date
            let seconds = max(0, Int(end.timeIntervalSince(started ?? end)))
            let breathing = live ? 0.55 + 0.45 * sin(context.date.timeIntervalSinceReferenceDate * 4) : 1
            HStack(spacing: 4) {
                ZStack {
                    if locked {
                        Image(systemName: "lock.fill")
                            .font(.system(size: 8.5, weight: .semibold))
                            .foregroundStyle(.white.opacity(live ? 0.55 : 0.4))
                            .transition(.pop)
                    } else {
                        Circle()
                            .fill(live ? Palette.blue : Color.white.opacity(0.35))
                            .frame(width: 6, height: 6)
                            .opacity(breathing)
                            .transition(.pop)
                    }
                }
                .frame(width: 10)
                Text(String(format: "%d:%02d", seconds / 60, seconds % 60))
                    .font(.system(size: 12.5, weight: .semibold).monospacedDigit())
                    .foregroundStyle(.white.opacity(live ? (locked ? 0.7 : 0.86) : 0.5))
            }
            .padding(.horizontal, locked ? 7 : 0)
            .frame(height: 20)
            .background(
                Capsule().fill(Color.white.opacity(locked && live ? 0.08 : 0))
            )
            .padding(.trailing, locked ? -7 : 0)   // the pill grows outward, the time stays put
        }
        .animation(Motion.morph, value: locked)
    }
}

/// The voice, across the whole island: what you just said starts at the
/// centre and flows out to both edges, so the wave is a short history of
/// your voice. Louder is taller. While Utter writes, it turns blue and a
/// shimmer travels outward.
struct VoiceWave: View {
    var processing: Bool
    var width: CGFloat
    @State private var changedAt = Date.distantPast
    @State private var state = WaveState()

    static let barWidth: CGFloat = 3
    static let gap: CGFloat = 2.6
    static let minHeight: CGFloat = 3
    static let maxHeight: CGFloat = 26

    var body: some View {
        TimelineView(.animation) { context in
            let t = context.date.timeIntervalSinceReferenceDate
            let k = min(1, max(0, context.date.timeIntervalSince(changedAt) / 0.4))
            let eased = k * k * (3 - 2 * k)
            let blend = processing ? eased : 1 - eased
            let count = Self.count(for: width)
            let heights = state.step(time: t, level: LevelMeter.shared.level, writing: blend, count: count)
            Canvas { ctx, size in
                let total = CGFloat(count) * Self.barWidth + CGFloat(count - 1) * Self.gap
                var x = (size.width - total) / 2
                let mid = size.height / 2
                let half = count / 2
                for i in 0..<count {
                    let h = heights[i]
                    let d = Double(abs(i - half)) / Double(max(half, 1))
                    let rect = CGRect(x: x, y: mid - h / 2, width: Self.barWidth, height: h)
                    ctx.fill(Path(roundedRect: rect, cornerRadius: Self.barWidth / 2),
                             with: .color(Self.color(distance: d, t, blend)))
                    x += Self.barWidth + Self.gap
                }
            }
        }
        .frame(width: max(0, width))
        .onChange(of: processing) { _, _ in changedAt = Date() }
    }

    /// An odd number of bars, so one sits right under the middle of the notch.
    static func count(for width: CGFloat) -> Int {
        let n = max(9, Int((width + gap) / (barWidth + gap)))
        return n % 2 == 0 ? n - 1 : n
    }

    /// White fading towards the edges while listening; blue with a moving
    /// highlight while writing.
    private static func color(distance d: Double, _ t: Double, _ blend: Double) -> Color {
        let edge = 1 - 0.6 * pow(d, 1.5)
        let shimmer = 0.5 + 0.5 * sin(t * 7 - d * 9)
        let opacity = edge * (1 - blend * (0.5 - 0.5 * shimmer))
        return Color(red: 1 - 0.61 * blend, green: 1 - 0.18 * blend, blue: 1).opacity(opacity)
    }
}

/// The wave's memory and motion. Mic loudness is sampled 45 times a second
/// into a short history; bar n from the centre shows the loudness from n
/// samples ago. Each bar eases towards its target every frame, quick to rise
/// and slower to fall, so it moves like liquid rather than flickering.
final class WaveState {
    private var heights: [CGFloat] = []
    private var history: [Double] = []
    private var last: Double = 0
    private var sinceSample: Double = 0
    private static let sampleRate = 45.0

    func step(time t: Double, level: CGFloat, writing blend: Double, count: Int) -> [CGFloat] {
        let half = count / 2
        if heights.count != count {
            heights = Array(repeating: VoiceWave.minHeight, count: count)
            history = Array(repeating: 0, count: half + 1)
        }
        let dt = last == 0 ? 1.0 / 60 : min(0.05, max(0, t - last))
        last = t

        // Normal speech lands near the top; quiet speech still moves clearly.
        let loud = min(1, pow(Double(level), 0.75) * 1.45)
        sinceSample += dt
        while sinceSample >= 1 / Self.sampleRate {
            sinceSample -= 1 / Self.sampleRate
            history.removeLast()
            history.insert(loud, at: 0)
        }
        history[0] = max(history[0], loud) // the centre always shows right now

        let range = Double(VoiceWave.maxHeight - VoiceWave.minHeight)
        for i in 0..<count {
            let n = abs(i - half)
            let d = Double(n) / Double(max(half, 1))
            let taper = 1 - 0.5 * pow(d, 1.6)
            // A little per-bar texture so it reads as a voice, not a bar chart.
            let grain = 0.78 + 0.22 * sin(Double(i) * 2.39 + t * 6.1)
            // When it's quiet, a slow ripple keeps the wave alive.
            let ripple = 1.6 * (0.5 + 0.5 * sin(t * 3.2 - Double(n) * 0.42)) * (1 - d)
            let listening = range * history[min(n, history.count - 1)] * taper * grain + ripple
            let writing = 3 + 8 * (0.5 + 0.5 * sin(t * 7 - d * 9)) * taper
            let target = Double(VoiceWave.minHeight) + listening + (writing - listening) * blend
            let current = Double(heights[i])
            let rate = target > current ? 34.0 : 12.0
            heights[i] = CGFloat(current + (target - current) * (1 - exp(-rate * dt)))
        }
        return heights
    }
}

struct DoneMark: View {
    var body: some View {
        Image(systemName: "checkmark.circle.fill")
            .font(.system(size: 21, weight: .semibold))
            .symbolRenderingMode(.palette)
            .foregroundStyle(Color.black, Palette.green)
            .frame(width: 24, height: 24)
    }
}

// MARK: - notes

struct NoteRowView: View {
    let note: Note
    let row: NoteRow
    var perform: (Note.Action) -> Void
    @State private var appeared = false

    var body: some View {
        HStack(spacing: 7) {
            if let symbol = note.symbol {
                Image(systemName: symbol)
                    .font(.system(size: 12.5, weight: .semibold))
                    .symbolRenderingMode(.hierarchical)
                    .foregroundStyle(note.tone.symbolColor)
                    .symbolEffect(.bounce, value: appeared)
                    .frame(width: 16)
                    .onAppear { DispatchQueue.main.asyncAfter(deadline: .now() + 0.12) { appeared = true } }
            }
            Text(note.text)
                .font(Font(note.tone == .hint ? Island.hintFont : Island.noteFont))
                .foregroundStyle(note.tone.textColor)
                .lineLimit(2)
                .fixedSize(horizontal: false, vertical: true)
                .frame(width: row.textWidth, alignment: .leading)
            if let action = note.action {
                PillButton(title: action.title, small: true, prominent: true) { perform(action) }
                    .padding(.leading, 3)
            }
            if let keycap = note.keycap {
                Text(keycap)
                    .font(Font(Island.keycapFont))
                    .foregroundStyle(.white.opacity(0.9))
                    .padding(.horizontal, 6)
                    .frame(height: 20)
                    .background(RoundedRectangle(cornerRadius: 5, style: .continuous).fill(Color.white.opacity(0.14)))
                    .overlay(RoundedRectangle(cornerRadius: 5, style: .continuous)
                        .strokeBorder(Color.white.opacity(0.12), lineWidth: 0.5))
                    .padding(.leading, 1)
            }
        }
        .frame(height: row.height)
    }
}

enum Palette {
    static let green = Color(red: 0.19, green: 0.82, blue: 0.35)
    static let orange = Color(red: 1, green: 0.62, blue: 0.04)
    static let red = Color(red: 1, green: 0.27, blue: 0.23)
    static let blue = Color(red: 0.39, green: 0.82, blue: 1)
}

extension Note.Tone {
    var textColor: Color {
        self == .hint ? .white.opacity(0.58) : .white.opacity(0.94)
    }

    var symbolColor: Color {
        switch self {
        case .plain: return .white.opacity(0.75)
        case .hint: return .white.opacity(0.5)
        case .warning: return Palette.orange
        case .error: return Palette.red
        case .success: return Palette.green
        }
    }
}

// MARK: - the no-text-field card

struct CardView: View {
    @ObservedObject var controller: Controller

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Text("No text field selected")
                .font(.system(size: 13, weight: .semibold))
                .foregroundStyle(.white.opacity(0.95))
                .frame(height: 17)
            Text("Click into any text field to paste it there.")
                .font(.system(size: 12))
                .foregroundStyle(.white.opacity(0.5))
                .frame(height: 15)
                .padding(.top, 2)

            ScrollView(.vertical) {
                Text(controller.cardText)
                    .font(Font(Island.bodyFont))
                    .lineSpacing(Island.bodyLineSpacing)
                    .foregroundStyle(.white)
                    .fixedSize(horizontal: false, vertical: true)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .textSelection(.enabled)
            }
            .scrollIndicators(.automatic)
            .frame(height: controller.cardBodyHeight)
            .padding(Island.cardTextInset)
            .background(
                RoundedRectangle(cornerRadius: 14, style: .continuous)
                    .fill(Color.white.opacity(0.08))
                    .overlay(RoundedRectangle(cornerRadius: 14, style: .continuous)
                        .strokeBorder(Color.white.opacity(0.06), lineWidth: 1))
            )
            .padding(.top, 12)

            HStack(spacing: 8) {
                Spacer(minLength: 0)
                PillButton(title: "Dismiss", keyHint: KeyTap.shared.cancelKey == .esc ? "esc" : KeyTap.shared.cancelKey.label, prominent: false) { controller.dismissCard() }
                PillButton(title: "Copy", symbol: "doc.on.doc", prominent: true) { controller.copyCard() }
            }
            .frame(height: 30)
            .padding(.top, 14)
        }
        .padding(.horizontal, Island.cardPadding)
        .padding(.top, 10)
        .padding(.bottom, 18)
    }
}

/// A capsule button drawn by hand: system buttons render dimmed in a window
/// that never becomes active, and the island never does (so the app you're
/// typing in keeps its cursor).
struct PillButton: View {
    var title: String
    var symbol: String? = nil
    var keyHint: String? = nil
    var small = false
    var prominent: Bool
    var action: () -> Void

    var body: some View {
        Button(action: action) {
            HStack(spacing: 5) {
                if let symbol { Image(systemName: symbol).font(.system(size: small ? 10 : 11, weight: .semibold)) }
                Text(title).font(.system(size: small ? 12 : 13, weight: .semibold))
                if let keyHint {
                    Text(keyHint).font(.system(size: 10.5, weight: .medium)).opacity(0.45)
                }
            }
        }
        .buttonStyle(PillStyle(prominent: prominent, small: small))
    }
}

struct PillStyle: ButtonStyle {
    var prominent: Bool
    var small: Bool
    func makeBody(configuration: Configuration) -> some View {
        PillBody(configuration: configuration, prominent: prominent, small: small)
    }
}

private struct PillBody: View {
    let configuration: ButtonStyleConfiguration
    let prominent: Bool
    let small: Bool
    @State private var hovering = false

    var body: some View {
        configuration.label
            .foregroundStyle(prominent ? Color.black : Color.white)
            .padding(.horizontal, small ? 12 : 14)
            .frame(height: small ? 24 : 30)
            .background(
                Capsule().fill(prominent
                    ? Color.white.opacity(hovering ? 1 : 0.9)
                    : Color.white.opacity(hovering ? 0.2 : 0.13))
            )
            .contentShape(Capsule())
            .scaleEffect(configuration.isPressed ? 0.95 : 1)
            .animation(.spring(response: 0.22, dampingFraction: 0.7), value: configuration.isPressed)
            .animation(.easeOut(duration: 0.12), value: hovering)
            .onHover { hovering = $0 }
    }
}

// MARK: - motion pieces

/// A short, damped side-to-side shake, like a wrong password.
struct Shake: GeometryEffect {
    var amount: CGFloat
    var animatableData: CGFloat {
        get { amount }
        set { amount = newValue }
    }
    func effectValue(size: CGSize) -> ProjectionTransform {
        let progress = amount - amount.rounded(.down)
        let offset = sin(progress * .pi * 6) * 5 * (1 - progress)
        return ProjectionTransform(CGAffineTransform(translationX: offset, y: 0))
    }
}

/// Content comes into focus a beat after the shape starts to grow.
struct Bloom: ViewModifier {
    var progress: CGFloat
    func body(content: Content) -> some View {
        content
            .opacity(progress)
            .blur(radius: (1 - progress) * 5)
            .scaleEffect(0.86 + 0.14 * progress)
    }
}

extension AnyTransition {
    /// In: blur-to-sharp with a slight grow, just behind the shape.
    /// Out: a fast fade, so nothing gets squeezed as the shape shrinks.
    static var bloom: AnyTransition {
        .asymmetric(
            insertion: .modifier(active: Bloom(progress: 0), identity: Bloom(progress: 1))
                .animation(Motion.reduced ? .easeOut(duration: 0.15) : .spring(response: 0.36, dampingFraction: 0.88).delay(0.08)),
            removal: .opacity.animation(.easeOut(duration: 0.1))
        )
    }

    /// A springy pop, for the done check and the hands-free lock.
    static var pop: AnyTransition {
        .asymmetric(
            insertion: .scale(scale: 0.3).combined(with: .opacity)
                .animation(Motion.reduced ? .easeOut(duration: 0.15) : .spring(response: 0.3, dampingFraction: 0.55).delay(0.04)),
            removal: .opacity.animation(.easeOut(duration: 0.1))
        )
    }
}

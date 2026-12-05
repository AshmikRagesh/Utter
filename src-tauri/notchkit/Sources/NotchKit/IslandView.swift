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

    private var content: some View {
        VStack(spacing: 0) {
            band.frame(height: controller.metrics.height + (showsWings ? Island.drop : 0))
            if phase == .card {
                CardView(controller: controller).transition(.bloom)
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
                    AppBadge(icon: controller.appIcon, locked: controller.locked).transition(.bloom)
                }
            }
            .padding(.leading, Island.wingInset)
            .frame(width: Island.wing, alignment: .leading)

            Spacer(minLength: 0)

            ZStack(alignment: .trailing) {
                if phase == .done {
                    DoneMark().transition(.pop)
                } else if showsWings {
                    Waveform(processing: phase == .writing).transition(.bloom)
                }
            }
            .padding(.trailing, Island.wingInset + 1)
            .frame(width: Island.wing, alignment: .trailing)
        }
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

/// The app your words will land in. A small lock means hands-free.
struct AppBadge: View {
    let icon: NSImage?
    let locked: Bool

    var body: some View {
        ZStack(alignment: .bottomTrailing) {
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

            if locked {
                Image(systemName: "lock.fill")
                    .font(.system(size: 7, weight: .bold))
                    .foregroundStyle(.white)
                    .frame(width: 13, height: 13)
                    .background(Circle().fill(Color(white: 0.26)))
                    .overlay(Circle().strokeBorder(Color.black, lineWidth: 1.5))
                    .offset(x: 5, y: 4)
                    .transition(.pop)
            }
        }
        .frame(width: 22, height: 22)
    }
}

/// Nine bars that follow your voice at full height, then glide into a
/// travelling blue shimmer while Utter writes.
struct Waveform: View {
    var processing: Bool
    @State private var changedAt = Date.distantPast
    @State private var bars = BarState()

    static let count = 9
    static let width: CGFloat = 3
    static let spacing: CGFloat = 2.5
    static let minHeight: CGFloat = 4
    static let maxHeight: CGFloat = 24

    var body: some View {
        TimelineView(.animation) { context in
            let t = context.date.timeIntervalSinceReferenceDate
            let k = min(1, max(0, context.date.timeIntervalSince(changedAt) / 0.35))
            let eased = k * k * (3 - 2 * k)
            let blend = processing ? eased : 1 - eased
            let heights = bars.step(time: t, level: LevelMeter.shared.level, processing: blend)
            HStack(spacing: Self.spacing) {
                ForEach(0..<Self.count, id: \.self) { i in
                    Capsule()
                        .fill(Self.color(i, t, blend))
                        .frame(width: Self.width, height: heights[i])
                }
            }
            .frame(height: Self.maxHeight)
        }
        .onChange(of: processing) { _, _ in changedAt = Date() }
    }

    /// White while listening; blue (#64D2FF) with a moving highlight while writing.
    private static func color(_ i: Int, _ t: Double, _ blend: Double) -> Color {
        let shimmer = 0.5 + 0.5 * sin(t * 6.5 - Double(i) * 0.7)
        let opacity = 1 - blend * (0.45 - 0.45 * shimmer)
        return Color(red: 1 - 0.61 * blend, green: 1 - 0.18 * blend, blue: 1).opacity(opacity)
    }
}

/// Per-bar heights, each eased towards its target every frame so the bars
/// move like liquid instead of jumping with every mic reading.
final class BarState {
    private var heights = [CGFloat](repeating: Waveform.minHeight, count: Waveform.count)
    private var last: Double = 0
    private static let envelope: [Double] = [0.46, 0.66, 0.84, 0.96, 1, 0.96, 0.84, 0.66, 0.46]
    private static let phases: [Double] = [0.3, 2.1, 4.4, 1.2, 5.6, 3.3, 0.9, 4.9, 2.6]

    func step(time t: Double, level: CGFloat, processing blend: Double) -> [CGFloat] {
        let dt = last == 0 ? 1.0 / 60 : min(0.05, max(0, t - last))
        last = t
        // Normal speech lands near the top; quiet speech still moves clearly.
        let loud = min(1, pow(Double(level), 0.8) * 1.4)
        let range = Double(Waveform.maxHeight - Waveform.minHeight)
        for i in 0..<heights.count {
            let p = Self.phases[i]
            let jitter = 0.62 + 0.38 * (0.5 + 0.5 * sin(t * 9.3 + p)) * (0.6 + 0.4 * sin(t * 3.7 + p * 1.7))
            let listening = range * loud * Self.envelope[i] * jitter
            let writing = 6 * (0.5 + 0.5 * sin(t * 6.5 - Double(i) * 0.7))
            let target = Double(Waveform.minHeight) + listening + (writing - listening) * blend
            let current = Double(heights[i])
            let rate = target > current ? 30.0 : 11.0      // quick to rise, slower to fall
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
                PillButton(title: "Dismiss", keyHint: "esc", prominent: false) { controller.dismissCard() }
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

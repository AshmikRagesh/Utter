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
            band.frame(height: controller.metrics.height)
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
                        .font(.system(size: 11, weight: .semibold))
                        .foregroundStyle(.white)
                }
            }
            .frame(width: 18, height: 18)

            if locked {
                Image(systemName: "lock.fill")
                    .font(.system(size: 6, weight: .bold))
                    .foregroundStyle(.white)
                    .frame(width: 11, height: 11)
                    .background(Circle().fill(Color(white: 0.24)))
                    .overlay(Circle().strokeBorder(Color.black, lineWidth: 1.5))
                    .offset(x: 4, y: 3)
                    .transition(.pop)
            }
        }
        .frame(width: 18, height: 18)
    }
}

/// Six bars that follow your voice, then settle into a slow travelling
/// wave while Utter writes.
struct Waveform: View {
    var processing: Bool
    @State private var changedAt = Date.distantPast

    private static let envelope: [CGFloat] = [0.5, 0.78, 1, 0.92, 0.7, 0.46]

    var body: some View {
        TimelineView(.animation) { context in
            let t = context.date.timeIntervalSinceReferenceDate
            let k = CGFloat(min(1, max(0, context.date.timeIntervalSince(changedAt) / 0.32)))
            let eased = k * k * (3 - 2 * k)
            let blend = processing ? eased : 1 - eased
            HStack(spacing: 2.5) {
                ForEach(0..<6, id: \.self) { i in
                    Capsule()
                        .fill(Color.white.opacity(1 - 0.42 * blend))
                        .frame(width: 2.5, height: height(i, t, blend))
                }
            }
            .frame(height: 16)
        }
        .onChange(of: processing) { _, _ in changedAt = Date() }
    }

    private func height(_ i: Int, _ t: Double, _ blend: CGFloat) -> CGFloat {
        let level = min(1, LevelMeter.shared.level * 1.15)
        let wobble = CGFloat(0.74 + 0.26 * sin(t * 7.1 + Double(i) * 1.83) * cos(t * 2.9 + Double(i) * 0.61))
        let live = 3 + 13 * level * Waveform.envelope[i] * wobble
        let wave = 3 + 5 * CGFloat(0.5 + 0.5 * sin(t * 7.5 - Double(i) * 0.85))
        return live + (wave - live) * blend
    }
}

struct DoneMark: View {
    var body: some View {
        Image(systemName: "checkmark.circle.fill")
            .font(.system(size: 17, weight: .semibold))
            .symbolRenderingMode(.palette)
            .foregroundStyle(Color.black, Palette.green)
            .frame(width: 18, height: 18)
    }
}

// MARK: - notes

struct NoteRowView: View {
    let note: Note
    let row: NoteRow
    var perform: (Note.Action) -> Void

    var body: some View {
        HStack(spacing: 7) {
            if let symbol = note.symbol {
                Image(systemName: symbol)
                    .font(.system(size: 12.5, weight: .semibold))
                    .symbolRenderingMode(.hierarchical)
                    .foregroundStyle(note.tone.symbolColor)
                    .frame(width: 16)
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
                .font(.system(size: 12.5, weight: .semibold))
                .foregroundStyle(.white.opacity(0.5))
            .frame(height: 16)
            .padding(.bottom, 8)

            ScrollView(.vertical) {
                Text(controller.cardText)
                    .font(Font(Island.bodyFont))
                    .lineSpacing(Island.bodyLineSpacing)
                    .foregroundStyle(.white.opacity(0.95))
                    .fixedSize(horizontal: false, vertical: true)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .textSelection(.enabled)
            }
            .scrollIndicators(.automatic)
            .frame(height: controller.cardBodyHeight)
            .padding(.bottom, 14)

            HStack(spacing: 8) {
                Spacer(minLength: 0)
                PillButton(title: "Dismiss", keyHint: "esc", prominent: false) { controller.dismissCard() }
                PillButton(title: "Copy", symbol: "doc.on.doc", prominent: true) { controller.copyCard() }
            }
            .frame(height: 28)
        }
        .padding(.horizontal, Island.cardPadding)
        .padding(.top, 6)
        .padding(.bottom, 16)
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
            .padding(.horizontal, 12)
            .frame(height: small ? 24 : 28)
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
                .animation(Motion.reduced ? .easeOut(duration: 0.15) : .spring(response: 0.34, dampingFraction: 0.9).delay(0.07)),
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

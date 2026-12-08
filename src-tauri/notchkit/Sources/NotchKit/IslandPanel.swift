// A see-through panel that sits over the notch, above the menu bar, on every
// Space and over full-screen apps. It never becomes the active window, so the
// app you're dictating into keeps its focus and cursor.

import AppKit
import SwiftUI

final class IslandPanel: NSPanel {
    static let size = NSSize(width: 640, height: 360)
    private unowned let controller: Controller
    private var monitors: [Any] = []

    init(controller: Controller) {
        self.controller = controller
        super.init(
            contentRect: NSRect(origin: .zero, size: IslandPanel.size),
            styleMask: [.borderless, .nonactivatingPanel],
            backing: .buffered,
            defer: false
        )
        isFloatingPanel = true
        level = NSWindow.Level(rawValue: Int(CGWindowLevelForKey(.mainMenuWindow)) + 2)
        backgroundColor = .clear
        isOpaque = false
        hasShadow = false
        ignoresMouseEvents = true
        hidesOnDeactivate = false
        isReleasedWhenClosed = false
        animationBehavior = .none
        collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .stationary, .ignoresCycle]
        contentView = FirstMouseHostingView(rootView: IslandView(controller: controller))
    }

    override var canBecomeKey: Bool { false }
    override var canBecomeMain: Bool { false }

    /// Centre on the notch of the screen you're working on.
    func place() {
        guard let screen = NSScreen.main ?? NSScreen.screens.first else { return }
        let notchHeight = screen.safeAreaInsets.top
        // No notch: hang a compact island from the top edge instead.
        var metrics = NotchMetrics(width: 8, height: 30, hasNotch: false)
        if notchHeight > 0,
           let left = screen.auxiliaryTopLeftArea, let right = screen.auxiliaryTopRightArea {
            metrics = NotchMetrics(
                width: screen.frame.width - left.width - right.width,
                height: notchHeight,
                hasNotch: true
            )
        }
        if controller.metrics != metrics { controller.metrics = metrics }
        let frame = screen.frame
        let target = NSRect(x: frame.midX - IslandPanel.size.width / 2, y: frame.maxY - IslandPanel.size.height,
                            width: IslandPanel.size.width, height: IslandPanel.size.height)
        // Moving the window forces a redraw; skip it when nothing changed so
        // the opening animation never starts with a hitch.
        if self.frame != target { setFrame(target, display: true) }
    }

    // Clicks and scrolls only matter while the card is open or your words are
    // showing, and only on the island itself; everywhere else they go to the
    // apps underneath.
    func setInteractive(_ on: Bool) {
        monitors.forEach { NSEvent.removeMonitor($0) }
        monitors.removeAll()
        ignoresMouseEvents = true
        controller.setHovering(false)
        guard on else { return }
        acceptsMouseMovedEvents = true

        let update: (NSEvent) -> Void = { [weak self] event in
            guard let self else { return }
            // Clicking elsewhere doesn't close the card: clicking into a text
            // field is how you paste it there.
            let inside = self.islandContains(NSEvent.mouseLocation)
            self.ignoresMouseEvents = !inside
            self.controller.setHovering(inside)
        }
        if let global = NSEvent.addGlobalMonitorForEvents(matching: [.mouseMoved, .leftMouseDown], handler: update) {
            monitors.append(global)
        }
        if let local = NSEvent.addLocalMonitorForEvents(matching: [.mouseMoved], handler: { update($0); return $0 }) {
            monitors.append(local)
        }
        let inside = islandContains(NSEvent.mouseLocation)
        ignoresMouseEvents = !inside
        controller.setHovering(inside)
    }

    private func islandContains(_ point: NSPoint) -> Bool {
        let r = controller.islandRect
        let onScreen = NSRect(x: frame.minX + r.minX, y: frame.maxY - r.maxY, width: r.width, height: r.height)
        return onScreen.contains(point)
    }
}

final class FirstMouseHostingView<Content: View>: NSHostingView<Content> {
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

    /// Sideways scrolling over the island reads back through your words. A
    /// plain mouse wheel (no sideways motion) scrolls them too.
    override func scrollWheel(with event: NSEvent) {
        let dx = event.scrollingDeltaX, dy = event.scrollingDeltaY
        var delta = abs(dx) >= abs(dy) ? dx : dy
        if !event.hasPreciseScrollingDeltas { delta *= 8 }
        Controller.shared.scrollLive(delta)
    }
}

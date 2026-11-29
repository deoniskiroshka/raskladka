import AppKit
@preconcurrency import ApplicationServices
import RaskladkaCore
import ServiceManagement

@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate, NSMenuDelegate {
    private var statusItem: NSStatusItem!
    private var enabledItem: NSMenuItem!
    private var undoItem: NSMenuItem!
    private var loginItem: NSMenuItem!
    private var permissionItem: NSMenuItem!
    private var monitor: EventMonitor?
    private var timer: Timer?
    private var enabled = true

    private let enabledKey = "enabled"

    func applicationDidFinishLaunching(_ notification: Notification) {
        UserDefaults.standard.register(defaults: [enabledKey: true])
        enabled = UserDefaults.standard.bool(forKey: enabledKey)

        let spell = SystemSpellcheck()
        let detector = Detector.bundled(
            isKnownEnglish: { spell.isEnglish($0) },
            isKnownRussian: { spell.isRussian($0) }
        )
        let inputSources = InputSources()
        let monitor = EventMonitor(
            session: TypingSession(detector: detector),
            enabled: enabled,
            inputSources: inputSources
        )
        monitor.onCanUndoChange = { [weak self] canUndo in
            Task { @MainActor in
                self?.undoItem?.isEnabled = canUndo
            }
        }
        self.monitor = monitor

        buildMenu()
        if !accessibilityTrusted(prompt: false) {
            _ = accessibilityTrusted(prompt: true)
        }
        monitor.start()
        refresh()

        timer = Timer.scheduledTimer(withTimeInterval: 2, repeats: true) { [weak self] _ in
            Task { @MainActor in
                self?.refresh()
            }
        }
    }

    func applicationWillTerminate(_ notification: Notification) {
        monitor?.stop()
    }

    private func buildMenu() {
        statusItem = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
        if let button = statusItem.button {
            button.image = Self.menuIcon()
            button.imagePosition = .imageOnly
            button.toolTip = "Раскладка"
            button.setAccessibilityLabel("Раскладка")
        }

        let menu = NSMenu()
        menu.delegate = self

        enabledItem = menu.addItem(withTitle: "Включена", action: #selector(toggleEnabled), keyEquivalent: "")
        enabledItem.target = self

        undoItem = menu.addItem(withTitle: "Отменить последнюю замену", action: #selector(undoLastFix), keyEquivalent: "")
        undoItem.target = self
        undoItem.isEnabled = false

        loginItem = menu.addItem(withTitle: "Запускать при входе", action: #selector(toggleLogin), keyEquivalent: "")
        loginItem.target = self

        menu.addItem(.separator())

        permissionItem = menu.addItem(withTitle: "Доступность: проверяется", action: nil, keyEquivalent: "")
        permissionItem.isEnabled = false

        let settings = menu.addItem(
            withTitle: "Открыть настройки Доступности…",
            action: #selector(openAccessibility),
            keyEquivalent: ""
        )
        settings.target = self

        menu.addItem(.separator())
        let quit = menu.addItem(withTitle: "Выйти", action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q")
        quit.target = NSApp

        statusItem.menu = menu
    }

    func menuWillOpen(_ menu: NSMenu) {
        refresh()
    }

    private func refresh() {
        enabledItem.state = enabled ? .on : .off
        statusItem.button?.appearsDisabled = !enabled
        loginItem.state = SMAppService.mainApp.status == .enabled ? .on : .off

        let trusted = accessibilityTrusted(prompt: false)
        if trusted, monitor?.isRunning != true {
            monitor?.start()
        }
        if trusted {
            permissionItem.title = monitor?.isRunning == true
                ? "Доступность: разрешена"
                : "Доступность: разрешена, перехват не активен"
        } else {
            permissionItem.title = "Доступность: не разрешена"
        }
    }

    @objc private func toggleEnabled() {
        enabled.toggle()
        UserDefaults.standard.set(enabled, forKey: enabledKey)
        monitor?.setEnabled(enabled)
        refresh()
    }

    @objc private func undoLastFix() {
        monitor?.undoFromMenu()
        undoItem.isEnabled = false
    }

    @objc private func toggleLogin() {
        let service = SMAppService.mainApp
        do {
            if service.status == .enabled {
                try service.unregister()
            } else {
                try service.register()
            }
        } catch {
            NSApp.activate()
            let alert = NSAlert()
            alert.messageText = "Не удалось изменить автозапуск"
            alert.informativeText = "Перенесите «Раскладка» в папку «Программы» и попробуйте снова. \(error.localizedDescription)"
            alert.runModal()
        }
        refresh()
    }

    @objc private func openAccessibility() {
        let candidates = [
            "x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_Accessibility",
            "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility",
        ]
        for text in candidates {
            guard let url = URL(string: text) else { continue }
            if NSWorkspace.shared.open(url) { return }
        }
    }

    private func accessibilityTrusted(prompt: Bool) -> Bool {
        guard prompt else { return AXIsProcessTrusted() }
        // The C symbol is a non-const `extern CFStringRef`, which Swift 6 treats
        // as shared mutable state. Its value is this literal.
        let options = ["AXTrustedCheckOptionPrompt": true] as CFDictionary
        return AXIsProcessTrustedWithOptions(options)
    }

    private static func menuIcon() -> NSImage {
        let size = NSSize(width: 18, height: 18)
        let image = NSImage(size: size)
        image.lockFocus()
        let bounds = NSRect(origin: .zero, size: size).insetBy(dx: 1, dy: 1)
        let path = NSBezierPath(roundedRect: bounds, xRadius: 4, yRadius: 4)
        path.lineWidth = 1.4
        NSColor.black.setStroke()
        path.stroke()
        let title = "Р" as NSString
        let attributes: [NSAttributedString.Key: Any] = [
            .font: NSFont.systemFont(ofSize: 11, weight: .semibold),
            .foregroundColor: NSColor.black,
        ]
        let textSize = title.size(withAttributes: attributes)
        let origin = NSPoint(
            x: (size.width - textSize.width) / 2,
            y: (size.height - textSize.height) / 2 - 0.5
        )
        title.draw(at: origin, withAttributes: attributes)
        image.unlockFocus()
        image.isTemplate = true
        return image
    }
}

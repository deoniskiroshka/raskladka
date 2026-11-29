@preconcurrency import Carbon
import CoreGraphics
import Foundation
import RaskladkaCore

/// Watches keystrokes with a session event tap and asks `TypingSession` whether to fix the last word.
/// Keystrokes stay in memory only for the current word and are never written to disk.
final class EventMonitor: @unchecked Sendable {
    private let lock = NSLock()
    private var session: TypingSession
    private var enabled: Bool
    private let inputSources: InputSources
    private let poster = KeyPoster()
    private var machPort: CFMachPort?
    private var runLoopSource: CFRunLoopSource?
    private var lastCanUndo = false
    private var didLogTapFailure = false
    var onCanUndoChange: (@Sendable (Bool) -> Void)?

    init(session: TypingSession, enabled: Bool, inputSources: InputSources) {
        self.session = session
        self.enabled = enabled
        self.inputSources = inputSources
    }

    var isRunning: Bool { machPort != nil }

    func setEnabled(_ value: Bool) {
        lock.lock()
        enabled = value
        if !value {
            session.reset()
        }
        let canUndo = session.canUndo
        lock.unlock()
        publishUndo(canUndo)
    }

    func undoFromMenu() {
        lock.lock()
        let effect = session.menuUndo()
        let canUndo = session.canUndo
        lock.unlock()
        guard let effect else { return }
        apply(effect, replay: nil, proxy: nil)
        publishUndo(canUndo)
    }

    func start() {
        guard machPort == nil else { return }
        let mask = Self.eventMask
        let userInfo = Unmanaged.passUnretained(self).toOpaque()
        guard let port = CGEvent.tapCreate(
            tap: .cgSessionEventTap,
            place: .headInsertEventTap,
            options: .defaultTap,
            eventsOfInterest: mask,
            callback: Self.callback,
            userInfo: userInfo
        ) else {
            if !didLogTapFailure {
                didLogTapFailure = true
                let message = "Раскладка: не удалось включить перехват клавиатуры. Разрешите «Универсальный доступ» и откройте программу снова.\n"
                FileHandle.standardError.write(Data(message.utf8))
            }
            return
        }
        let source = CFMachPortCreateRunLoopSource(kCFAllocatorDefault, port, 0)
        CFRunLoopAddSource(CFRunLoopGetMain(), source, .commonModes)
        CGEvent.tapEnable(tap: port, enable: true)
        machPort = port
        runLoopSource = source
        inputSources.noteCurrent()
    }

    func stop() {
        if let machPort {
            CGEvent.tapEnable(tap: machPort, enable: false)
        }
        if let runLoopSource {
            CFRunLoopRemoveSource(CFRunLoopGetMain(), runLoopSource, .commonModes)
        }
        machPort = nil
        runLoopSource = nil
    }

    private static let callback: CGEventTapCallBack = { proxy, type, event, userInfo in
        guard let userInfo else { return Unmanaged.passUnretained(event) }
        let monitor = Unmanaged<EventMonitor>.fromOpaque(userInfo).takeUnretainedValue()
        return monitor.handle(proxy: proxy, type: type, event: event)
    }

    private static var eventMask: CGEventMask {
        var mask: CGEventMask = 0
        for type in [CGEventType.keyDown, .flagsChanged, .leftMouseDown, .rightMouseDown, .otherMouseDown] {
            mask |= 1 << type.rawValue
        }
        return mask
    }

    private func handle(proxy: CGEventTapProxy, type: CGEventType, event: CGEvent) -> Unmanaged<CGEvent>? {
        if type == .tapDisabledByTimeout || type == .tapDisabledByUserInput {
            if let machPort {
                CGEvent.tapEnable(tap: machPort, enable: true)
            }
            return Unmanaged.passUnretained(event)
        }

        // Injected keystrokes carry this marker. Ignore them so a fix does not
        // look like more typing (and so Backspace-to-undo does not undo itself).
        if event.getIntegerValueField(.eventSourceUserData) == KeyPoster.magic {
            return Unmanaged.passUnretained(event)
        }

        if isMouse(type) {
            lock.lock()
            _ = session.handle(.cancel)
            let canUndo = session.canUndo
            lock.unlock()
            publishUndo(canUndo)
            return Unmanaged.passUnretained(event)
        }

        guard type == .keyDown || type == .flagsChanged else {
            return Unmanaged.passUnretained(event)
        }

        if IsSecureEventInputEnabled() {
            lock.lock()
            session.reset()
            lock.unlock()
            publishUndo(false)
            return Unmanaged.passUnretained(event)
        }

        if type == .flagsChanged {
            let flags = event.flags
            if flags.contains(.maskCommand) || flags.contains(.maskControl) || flags.contains(.maskAlternate) {
                lock.lock()
                _ = session.handle(.cancel)
                let canUndo = session.canUndo
                lock.unlock()
                publishUndo(canUndo)
            }
            return Unmanaged.passUnretained(event)
        }

        lock.lock()
        let isEnabled = enabled
        lock.unlock()
        guard isEnabled else { return Unmanaged.passUnretained(event) }

        if !inputSources.currentAllowsFixing() {
            lock.lock()
            session.reset()
            lock.unlock()
            publishUndo(false)
            return Unmanaged.passUnretained(event)
        }

        let input = interpret(event)
        lock.lock()
        let effect = session.handle(input)
        let canUndo = session.canUndo
        lock.unlock()
        publishUndo(canUndo)

        switch effect {
        case .none:
            return Unmanaged.passUnretained(event)
        case .replace(let deleteCount, let insert, let script):
            let replay = Replay(
                keyCode: CGKeyCode(truncatingIfNeeded: event.getIntegerValueField(.keyboardEventKeycode)),
                flags: event.flags,
                text: event.unicodeText
            )
            apply(.replace(deleteCount: deleteCount, insert: insert, switchTo: script), replay: replay, proxy: proxy)
            return nil
        case .undo(let deleteCount, let insert, let script):
            apply(.undo(deleteCount: deleteCount, insert: insert, switchTo: script), replay: nil, proxy: proxy)
            return nil
        }
    }

    private func apply(_ effect: SessionEffect, replay: Replay?, proxy: CGEventTapProxy?) {
        switch effect {
        case .none:
            break
        case .replace(let deleteCount, let insert, let script):
            poster.post(deleteCount: deleteCount, insert: insert, replay: replay, proxy: proxy)
            inputSources.switchTo(script)
        case .undo(let deleteCount, let insert, let script):
            poster.post(deleteCount: deleteCount, insert: insert, replay: nil, proxy: proxy)
            inputSources.switchTo(script)
        }
    }

    private func publishUndo(_ canUndo: Bool) {
        guard canUndo != lastCanUndo else { return }
        lastCanUndo = canUndo
        let notify = onCanUndoChange
        DispatchQueue.main.async {
            notify?(canUndo)
        }
    }

    private func isMouse(_ type: CGEventType) -> Bool {
        type == .leftMouseDown || type == .rightMouseDown || type == .otherMouseDown
    }

    private func interpret(_ event: CGEvent) -> SessionInput {
        let flags = event.flags
        if flags.contains(.maskCommand) || flags.contains(.maskControl) || flags.contains(.maskAlternate) {
            return .cancel
        }
        let keyCode = event.getIntegerValueField(.keyboardEventKeycode)
        if Self.navigation.contains(keyCode) { return .cancel }
        if keyCode == 51 { return .backspace }
        if keyCode == 36 || keyCode == 76 { return .separator("\n") }
        if keyCode == 48 { return .separator("\t") }
        if keyCode == 49 { return .separator(" ") }

        guard let text = event.unicodeText, text.count == 1, let character = text.first else {
            return .cancel
        }
        if character == " " || character == "\t" || character == "\n" || character == "\r" {
            return .separator(character == "\r" ? "\n" : character)
        }
        if KeyRole.isPoison(character) || KeyRole.isWordCharacter(character) {
            return .character(character)
        }
        return .separator(character)
    }

    /// Escape, arrows, home/end, page up/down, forward delete.
    private static let navigation: Set<Int64> = [53, 117, 115, 116, 119, 121, 123, 124, 125, 126]
}

private struct Replay {
    var keyCode: CGKeyCode
    var flags: CGEventFlags
    var text: String?
}

private final class KeyPoster: @unchecked Sendable {
    static let magic: Int64 = 0x5241_534B
    private let source: CGEventSource?

    init() {
        source = CGEventSource(stateID: .hidSystemState)
        source?.userData = Self.magic
    }

    func post(deleteCount: Int, insert: String, replay: Replay?, proxy: CGEventTapProxy?) {
        var events: [CGEvent] = []
        for _ in 0..<max(0, deleteCount) {
            events.append(contentsOf: pair(keyCode: 0x33, flags: [], text: nil))
        }
        for character in insert {
            events.append(contentsOf: pair(keyCode: 0, flags: [], text: String(character)))
        }
        if let replay {
            let kept = replay.flags.intersection([.maskShift, .maskAlphaShift])
            events.append(contentsOf: pair(keyCode: replay.keyCode, flags: kept, text: replay.text))
        }
        var time = mach_absolute_time()
        for event in events {
            time &+= 2000
            event.timestamp = time
            event.setIntegerValueField(.eventSourceUserData, value: Self.magic)
            if let proxy {
                event.tapPostEvent(proxy)
            } else {
                event.post(tap: .cghidEventTap)
            }
        }
    }

    private func pair(keyCode: CGKeyCode, flags: CGEventFlags, text: String?) -> [CGEvent] {
        guard let down = CGEvent(keyboardEventSource: source, virtualKey: keyCode, keyDown: true),
              let up = CGEvent(keyboardEventSource: source, virtualKey: keyCode, keyDown: false) else {
            return []
        }
        down.flags = flags
        up.flags = flags
        if let text, !text.isEmpty {
            down.setUnicode(text)
            up.setUnicode(text)
        }
        return [down, up]
    }
}

extension CGEvent {
    var unicodeText: String? {
        var length = 0
        var buffer = [UniChar](repeating: 0, count: 8)
        keyboardGetUnicodeString(maxStringLength: 8, actualStringLength: &length, unicodeString: &buffer)
        guard length > 0 else { return nil }
        return String(utf16CodeUnits: buffer, count: length)
    }

    func setUnicode(_ text: String) {
        let units = Array(text.utf16)
        units.withUnsafeBufferPointer { pointer in
            guard let base = pointer.baseAddress else { return }
            keyboardSetUnicodeString(stringLength: units.count, unicodeString: base)
        }
    }
}

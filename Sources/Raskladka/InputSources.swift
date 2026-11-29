// Carbon exports the TIS property names as C globals. @preconcurrency keeps
// Swift 6 from treating those `extern` symbols as shared mutable state.
@preconcurrency import Carbon
import Foundation
import RaskladkaCore

/// Text Input Source property names are `CFString` in some SDKs and `Unmanaged<CFString>` in others.
private enum TISString {
    static func unwrap(_ value: CFString) -> CFString { value }
    static func unwrap(_ value: Unmanaged<CFString>) -> CFString { value.takeUnretainedValue() }
}

/// Switches the current keyboard layout with the Text Input Source APIs.
/// Remembers the layout the user was actually using for each language.
final class InputSources: @unchecked Sendable {
    private var preferredID: [Script: String] = [:]

    func noteCurrent() {
        guard let source = Self.current(), let id = Self.identifier(source) else { return }
        let languages = Self.languages(source)
        guard Self.isSupported(id: id, languages: languages), let script = Self.script(languages: languages, id: id) else {
            return
        }
        preferredID[script] = id
    }

    func currentAllowsFixing() -> Bool {
        guard let source = Self.current(), let id = Self.identifier(source) else { return false }
        return Self.isSupported(id: id, languages: Self.languages(source))
    }

    /// Call after the replacement keystrokes have been posted. Safe from the event-tap callback on the main thread.
    func switchTo(_ script: Script) {
        if Thread.isMainThread {
            apply(script)
        } else {
            DispatchQueue.main.async { [self] in
                self.apply(script)
            }
        }
    }

    private func apply(_ script: Script) {
        noteCurrent()
        guard currentScript() != script else { return }
        guard let source = bestSource(for: script) else { return }
        TISSelectInputSource(source)
    }

    private func currentScript() -> Script? {
        guard let source = Self.current(), let id = Self.identifier(source) else { return nil }
        return Self.script(languages: Self.languages(source), id: id)
    }

    private func bestSource(for script: Script) -> TISInputSource? {
        let sources = selectableSources(for: script)
        if let remembered = preferredID[script],
           let match = sources.first(where: { Self.identifier($0) == remembered }) {
            return match
        }
        return sources.min { lhs, rhs in
            Self.rank(Self.identifier(lhs) ?? "", script: script) < Self.rank(Self.identifier(rhs) ?? "", script: script)
        }
    }

    private func selectableSources(for script: Script) -> [TISInputSource] {
        Self.allSources().filter { source in
            guard Self.bool(source, TISString.unwrap(kTISPropertyInputSourceIsSelectCapable)) else { return false }
            guard Self.string(source, TISString.unwrap(kTISPropertyInputSourceCategory))
                == (TISString.unwrap(kTISCategoryKeyboardInputSource) as String) else {
                return false
            }
            guard let id = Self.identifier(source) else { return false }
            let languages = Self.languages(source)
            guard Self.isSupported(id: id, languages: languages) else { return false }
            return Self.script(languages: languages, id: id) == script
        }
    }

    /// QWERTY (ABC, US, British, …) and ЙЦУКЕН (Russian / Russian — PC). Phonetic, Dvorak and Colemak are ignored.
    static func isSupported(id: String, languages: [String]) -> Bool {
        let value = id.lowercased()
        if isBlocked(value) { return false }
        if script(languages: languages, id: value) != nil { return true }
        return value.contains("russian") || value.contains(".abc") || value.hasSuffix("abc")
            || value.contains(".us") || value.contains("british") || value.contains("australian")
    }

    private static func script(languages: [String], id: String) -> Script? {
        let foldedID = id.lowercased()
        let folded = languages.map { $0.lowercased() }
        if folded.contains(where: { $0 == "ru" || $0.hasPrefix("ru-") || $0.hasPrefix("ru_") }) || foldedID.contains("russian") {
            return .russian
        }
        if folded.contains(where: { $0 == "en" || $0.hasPrefix("en-") || $0.hasPrefix("en_") }) {
            return .english
        }
        return nil
    }

    private static func isBlocked(_ id: String) -> Bool {
        let blocked = ["dvorak", "colemak", "workman", "phonetic", "translit", "azerty", "qwertz", "qwerty"]
        return blocked.contains { id.contains($0) }
    }

    private static func rank(_ id: String, script: Script) -> Int {
        let value = id.lowercased()
        if isBlocked(value) { return 100 }
        switch script {
        case .russian:
            // «Русская» и «Русская — ПК» обе ЙЦУКЕН. Не перетягивать человека
            // с одной на другую: если он ещё ни разу не включал русскую,
            // берём ту, что стоит первой в его списке.
            if value.contains("russian") { return 0 }
            return 5
        case .english:
            if value.contains(".abc") || value.hasSuffix("abc") { return 0 }
            if value.contains(".us") { return 1 }
            if value.contains("british") { return 2 }
            return 5
        }
    }

    private static func current() -> TISInputSource? {
        TISCopyCurrentKeyboardInputSource()?.takeRetainedValue()
    }

    private static func allSources() -> [TISInputSource] {
        guard let list = TISCreateInputSourceList(nil, false)?.takeRetainedValue() as? [TISInputSource] else {
            return []
        }
        return list
    }

    private static func identifier(_ source: TISInputSource) -> String? {
        string(source, TISString.unwrap(kTISPropertyInputSourceID))
    }

    private static func languages(_ source: TISInputSource) -> [String] {
        guard let pointer = TISGetInputSourceProperty(source, TISString.unwrap(kTISPropertyInputSourceLanguages)) else {
            return []
        }
        let array = Unmanaged<CFArray>.fromOpaque(pointer).takeUnretainedValue()
        return (array as? [String]) ?? []
    }

    private static func string(_ source: TISInputSource, _ key: CFString) -> String? {
        guard let pointer = TISGetInputSourceProperty(source, key) else { return nil }
        return Unmanaged<CFString>.fromOpaque(pointer).takeUnretainedValue() as String
    }

    private static func bool(_ source: TISInputSource, _ key: CFString) -> Bool {
        guard let pointer = TISGetInputSourceProperty(source, key) else { return false }
        let value = Unmanaged<CFBoolean>.fromOpaque(pointer).takeUnretainedValue()
        return CFBooleanGetValue(value)
    }
}

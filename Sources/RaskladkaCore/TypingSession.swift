import Foundation

public enum SessionInput: Equatable, Sendable {
    /// A letter, or a symbol that can stand for a letter in the other layout.
    case character(Character)
    case backspace
    /// Space, Enter, or punctuation that ends a word. The character stays in the text.
    case separator(Character)
    /// Caret moved, or a shortcut modifier was held. Tracking is no longer trustworthy.
    case cancel
}

public enum SessionEffect: Equatable, Sendable {
    case none
    /// Delete `deleteCount` characters before the caret and insert `insert`, then switch layout.
    case replace(deleteCount: Int, insert: String, switchTo: Script)
    /// The same shape as `replace`, used for undoing a fix.
    case undo(deleteCount: Int, insert: String, switchTo: Script)
}

/// In-memory tracker for the word currently being typed.
///
/// The monitor feeds it keys; it never stores them on disk. After a fix,
/// the very next Backspace reverts that fix, and the menu can revert it
/// until the caret moves away.
public struct TypingSession: Sendable {
    private let detector: Detector
    private var buffer = ""
    private var skipping = false
    private var suppressed: String?
    private var pending: PendingFix?

    public init(detector: Detector) {
        self.detector = detector
    }

    public var canUndo: Bool { pending != nil }

    public mutating func reset() {
        buffer = ""
        skipping = false
        suppressed = nil
        pending = nil
    }

    public mutating func handle(_ input: SessionInput) -> SessionEffect {
        switch input {
        case .cancel:
            reset()
            return .none

        case .backspace:
            return handleBackspace()

        case .separator(let separator):
            return handleSeparator(separator)

        case .character(let character):
            handleCharacter(character)
            return .none
        }
    }

    public mutating func menuUndo() -> SessionEffect? {
        guard let pending else { return nil }
        let effect = SessionEffect.undo(
            deleteCount: pending.corrected.count + 1 + pending.trailing.count,
            insert: pending.original + String(pending.separator) + pending.trailing,
            switchTo: pending.restore
        )
        self.pending = nil
        return effect
    }

    private mutating func handleBackspace() -> SessionEffect {
        if let pending, pending.trailing.isEmpty {
            let effect = SessionEffect.undo(
                deleteCount: pending.corrected.count + 1,
                insert: pending.original,
                switchTo: pending.restore
            )
            buffer = pending.original
            suppressed = pending.original
            skipping = false
            self.pending = nil
            return effect
        }

        if var fix = pending, !fix.trailing.isEmpty {
            fix.trailing.removeLast()
            pending = fix
        }
        if skipping {
            skipping = false
            buffer = ""
            return .none
        }
        if !buffer.isEmpty {
            buffer.removeLast()
        }
        return .none
    }

    private mutating func handleSeparator(_ separator: Character) -> SessionEffect {
        if skipping {
            skipping = false
            buffer = ""
            note(separator)
            return .none
        }

        let token = buffer
        buffer = ""
        guard !token.isEmpty else {
            note(separator)
            return .none
        }
        if token == suppressed {
            suppressed = nil
            note(separator)
            return .none
        }
        suppressed = nil

        guard let replacement = detector.correction(for: token), replacement != token else {
            note(separator)
            return .none
        }
        let switchTo: Script = replacement.contains(where: LayoutMap.isCyrillicLetter) ? .russian : .english
        pending = PendingFix(
            original: token,
            corrected: replacement,
            separator: separator,
            trailing: "",
            restore: switchTo.other
        )
        return .replace(deleteCount: token.count, insert: replacement, switchTo: switchTo)
    }

    private mutating func handleCharacter(_ character: Character) {
        if KeyRole.isPoison(character) {
            skipping = true
            buffer = ""
            note(character)
            return
        }
        if skipping {
            note(character)
            return
        }
        if !buffer.isEmpty && clashes(buffer, character) {
            buffer = String(character)
            note(character)
            return
        }
        if buffer.count >= 48 {
            skipping = true
            buffer = ""
            note(character)
            return
        }
        guard KeyRole.isWordCharacter(character) else {
            skipping = true
            buffer = ""
            note(character)
            return
        }
        buffer.append(character)
        note(character)
    }

    private mutating func note(_ character: Character) {
        pending?.trailing.append(character)
    }

    private func clashes(_ buffer: String, _ character: Character) -> Bool {
        let bufferIsCyrillic = buffer.contains(where: LayoutMap.isCyrillicLetter)
        let bufferIsLatin = buffer.contains { LayoutMap.isLatinLetter($0) || LayoutMap.isStandIn($0) }
        if LayoutMap.isCyrillicLetter(character) && bufferIsLatin && !bufferIsCyrillic { return true }
        if (LayoutMap.isLatinLetter(character) || LayoutMap.isStandIn(character)) && bufferIsCyrillic && !bufferIsLatin {
            return true
        }
        return false
    }
}

private struct PendingFix: Sendable {
    var original: String
    var corrected: String
    var separator: Character
    var trailing: String
    var restore: Script
}

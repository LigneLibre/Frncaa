import Foundation
import HQChatCore

/// What a username may contain: the core's rule, which the server applies too,
/// so a bad handle fails before a round-trip.
enum UsernameRule {
    /// The rule in a few words, for field hints.
    static let hint = usernameHint()

    /// What is sent: trimmed. Case is kept, it is what others see.
    static func normalized(_ raw: String) -> String {
        raw.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    /// Strips everything the rule forbids, for live filtering as the user types.
    static func sanitized(_ raw: String) -> String { usernameSanitized(raw: raw) }

    /// `nil` when the name is acceptable; otherwise the reason, in words for
    /// the person choosing it.
    static func rejectionReason(_ raw: String) -> String? { usernameRejection(raw: raw) }

    static func isValid(_ raw: String) -> Bool { rejectionReason(raw) == nil }
}

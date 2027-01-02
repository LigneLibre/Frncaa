package hqchat.app

import hqchat.core.usernameHint
import hqchat.core.usernameRejection
import hqchat.core.usernameSanitized

/**
 * What a username may contain: the core's rule, which the server applies too,
 * so a bad one is refused, and explained, before anything is sent.
 */
object UsernameRule {
    /** The rule in a few words, for the line under a field. */
    val HINT: String by lazy { usernameHint() }

    /** Trimmed; case is kept, it is what others see. */
    fun normalized(raw: String): String = raw.trim()

    /** What a field keeps as the user types: allowed characters only, capped. */
    fun sanitized(raw: String): String = usernameSanitized(raw)

    /** Why [raw] cannot be claimed, in a few words; null when it can. */
    fun rejectionReason(raw: String): String? = usernameRejection(raw)

    fun isValid(raw: String): Boolean = rejectionReason(raw) == null
}

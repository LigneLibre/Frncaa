//! What a username may be: the one rule the server enforces and both apps
//! apply before anything is sent.

/// Fewest characters in a username.
pub const MIN_LENGTH: usize = 3;
/// Most characters in a username.
pub const MAX_LENGTH: usize = 32;
/// The rule in a few words, for the line under a field.
pub const HINT: &str = "3–32 characters · letters, numbers and _ only";

/// Names only the deployment's own accounts may hold, in lowercase.
pub const RESERVED: [&str; 22] = [
    "admin",
    "administrator",
    "root",
    "system",
    "support",
    "help",
    "contact",
    "info",
    "security",
    "test",
    "tester",
    "bot",
    "moderator",
    "mod",
    "staff",
    "team",
    "owner",
    "founder",
    "helper",
    "hqchat",
    "frnca",
    "frncaa",
];

fn is_allowed(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// Whether `name`, exactly as written, has the form of a username.
pub fn is_well_formed(name: &str) -> bool {
    name.chars().all(is_allowed) && (MIN_LENGTH..=MAX_LENGTH).contains(&name.len())
}

/// Whether `name` is reserved, in any case.
pub fn is_reserved(name: &str) -> bool {
    RESERVED.iter().any(|r| r.eq_ignore_ascii_case(name))
}

/// What a field keeps as the user types: the allowed characters, up to the
/// longest a name can be.
pub fn sanitized(raw: &str) -> String {
    raw.chars()
        .filter(|c| is_allowed(*c))
        .take(MAX_LENGTH)
        .collect()
}

/// Why `raw`, trimmed, cannot be claimed, in words for the person choosing
/// it; `None` when it can.
pub fn rejection(raw: &str) -> Option<&'static str> {
    let name = raw.trim();
    let length = name.chars().count();
    if name.is_empty() {
        Some("pick a username")
    } else if length < MIN_LENGTH {
        Some("at least 3 characters")
    } else if length > MAX_LENGTH {
        Some("at most 32 characters")
    } else if !is_well_formed(name) {
        Some("letters, numbers and _ only")
    } else if is_reserved(name) {
        Some("that username is reserved")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_three_to_thirty_two_ascii_letters_digits_and_underscores() {
        for good in ["alice", "a_1", "AlIcE", &"a".repeat(32)] {
            assert!(is_well_formed(good), "{good}");
            assert_eq!(rejection(good), None, "{good}");
        }
        // Lookalikes: a Cyrillic letter, a fullwidth one; an Arabic digit.
        for bad in ["a-b", "аlice", "ａlice", "al٣ce", "a b c", "ab\n"] {
            assert!(!is_well_formed(bad), "{bad}");
        }
        assert!(!is_well_formed(" alice"), "the form is of the name as sent");
    }

    #[test]
    fn a_refusal_says_why() {
        assert_eq!(rejection("  "), Some("pick a username"));
        assert_eq!(rejection("ab"), Some("at least 3 characters"));
        assert_eq!(rejection("éé"), Some("at least 3 characters"));
        assert_eq!(rejection(&"a".repeat(33)), Some("at most 32 characters"));
        assert_eq!(rejection("a-b"), Some("letters, numbers and _ only"));
        assert_eq!(rejection(" RooT "), Some("that username is reserved"));
        assert_eq!(rejection(" alice\n"), None, "what surrounds it is trimmed");
    }

    #[test]
    fn the_words_and_the_list_match_the_rule() {
        assert!(HINT.contains(&format!("{MIN_LENGTH}–{MAX_LENGTH}")));
        assert!(rejection("ab").unwrap().contains(&MIN_LENGTH.to_string()));
        let long = "a".repeat(33);
        assert!(rejection(&long).unwrap().contains(&MAX_LENGTH.to_string()));
        for name in RESERVED {
            assert!(is_well_formed(name) && is_reserved(&name.to_uppercase()));
            assert_eq!(name, name.to_lowercase());
        }
    }

    #[test]
    fn a_field_keeps_only_what_a_name_can_hold() {
        assert_eq!(sanitized(" alice; DROP "), "aliceDROP");
        assert_eq!(sanitized("../../admin"), "admin");
        // Filtered first, then cut: what is dropped does not use up length.
        let pasted = format!("{}{}", "-".repeat(40), "a".repeat(40));
        assert_eq!(sanitized(&pasted), "a".repeat(32));
    }
}

//! The one rule that decides whether a key name holds a credential.

/// Key names, lower-cased with `-` and `_` removed, after which the rest of
/// the line is a credential, as in `Authorization: Bearer <token>`.
const CREDENTIAL_HEADERS: [&[u8]; 4] = [
    b"authorization",
    b"proxyauthorization",
    b"cookie",
    b"setcookie",
];

/// Endings of key names, lower-cased with `-` and `_` removed, whose value is
/// a secret. `apikey` covers `api_key`, `apiKey` and `X-Api-Key` too.
const SECRET_KEY_SUFFIXES: [&[u8]; 6] = [
    b"apikey",
    b"token",
    b"password",
    b"passwordconfirmation",
    b"passkey",
    b"secret",
];

/// How many trailing normalized bytes of a key name are kept: enough for the
/// longest header or suffix.
const KEPT: usize = 24;

/// How far the secret after a key name reaches in free text when it is not
/// quoted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum KeyKind {
    /// To the end of the line.
    Header,
    /// To the first delimiter, as in `apikey=<key>&page=1`.
    Value,
}

/// Classifies a key name as written in JSON, a header, a query or free text.
///
/// The name is compared in any ASCII case with `-` and `_` removed, and with
/// their percent-encoded forms (`%2D`, `%5F`) removed, so `apiKey`,
/// `api_key`, `API-KEY`, `api%5Fkey` and `X-Api-Key` all name `apikey`. A
/// name naming a credential header exactly is a [`KeyKind::Header`]; one
/// ending in a secret suffix, such as `clientSecret` or `accessToken`, is a
/// [`KeyKind::Value`]. Nothing is allocated.
pub(super) fn classify_key(name: &[u8]) -> Option<KeyKind> {
    let mut tail = [0_u8; KEPT];
    let mut total = 0_usize;
    let mut at = 0;
    while let Some(&byte) = name.get(at) {
        if byte == b'%'
            && let Some(encoded) = name.get(at.saturating_add(1)..at.saturating_add(3))
            && (encoded.eq_ignore_ascii_case(b"2d") || encoded.eq_ignore_ascii_case(b"5f"))
        {
            at = at.saturating_add(3);
            continue;
        }
        at = at.saturating_add(1);
        if matches!(byte, b'-' | b'_') {
            continue;
        }
        if total >= KEPT {
            tail.copy_within(1.., 0);
        }
        if let Some(slot) = tail.get_mut(total.min(KEPT - 1)) {
            *slot = byte.to_ascii_lowercase();
        }
        total = total.saturating_add(1);
    }
    let kept = tail.get(..total.min(KEPT)).unwrap_or_default();
    if total <= KEPT && CREDENTIAL_HEADERS.contains(&kept) {
        Some(KeyKind::Header)
    } else if SECRET_KEY_SUFFIXES
        .iter()
        .any(|suffix| kept.ends_with(suffix))
    {
        Some(KeyKind::Value)
    } else {
        None
    }
}

/// Reports whether a key name holds a credential.
///
/// # Examples
///
/// ```
/// use sonarr_core::redact::is_sensitive_key;
///
/// assert!(is_sensitive_key("apiKey"));
/// assert!(is_sensitive_key("X-Api-Key"));
/// assert!(is_sensitive_key("api%5Fkey"));
/// assert!(is_sensitive_key("Authorization"));
/// assert!(!is_sensitive_key("tokenExpiry"));
/// ```
#[must_use]
pub fn is_sensitive_key(name: &str) -> bool {
    classify_key(name.as_bytes()).is_some()
}

#[cfg(test)]
mod tests {
    use super::{KeyKind, classify_key, is_sensitive_key};

    #[test]
    fn matches_every_spelling_of_a_sensitive_key() {
        for name in [
            "apikey",
            "apiKey",
            "api_key",
            "API-KEY",
            "api%5Fkey",
            "api%2dkey",
            "x-api-key",
            "password",
            "passwordConfirmation",
            "proxyPassword",
            "passkey",
            "token",
            "accessToken",
            "refresh_token",
            "secret",
            "oidcClientSecret",
        ] {
            assert_eq!(
                classify_key(name.as_bytes()),
                Some(KeyKind::Value),
                "{name}"
            );
        }
        for name in [
            "Authorization",
            "proxy-authorization",
            "Cookie",
            "Set-Cookie",
        ] {
            assert_eq!(
                classify_key(name.as_bytes()),
                Some(KeyKind::Header),
                "{name}"
            );
        }
    }

    #[test]
    fn leaves_ordinary_keys_alone() {
        for name in [
            "",
            "name",
            "tokenExpiry",
            "passwordRequired",
            "apiKeyId_",
            "host",
            "cookies",
            "authorizationUrl",
            "api%41key",
        ] {
            assert!(!is_sensitive_key(name), "{name}");
        }
    }

    #[test]
    fn a_long_name_still_matches_by_its_ending() {
        let long = format!("{}Token", "x".repeat(100));
        assert!(is_sensitive_key(&long));
        let long_header = format!("{}authorization", "x".repeat(100));
        assert_eq!(classify_key(long_header.as_bytes()), None);
    }
}

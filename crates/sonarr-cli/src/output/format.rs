//! Pure value formatters for human-readable CLI output. All functions are
//! total (absent/invalid input → empty string or a safe default) and never
//! panic, so callers can use them directly in row/field construction.

use bytesize::ByteSize;

/// Converts a small count/width to `f64` without a lossy `as` cast.
fn to_f64(n: usize) -> f64 {
    f64::from(u32::try_from(n).unwrap_or(u32::MAX))
}

/// Humanizes a byte count using IEC/binary units (`174.4 GiB`). Negative
/// values (which should not occur) render as `0 B`.
pub(crate) fn bytes(value: i64) -> String {
    let n = u64::try_from(value).unwrap_or(0);
    ByteSize::b(n).display().iec().to_string()
}

/// [`bytes`] over a generated `Option<i64>`; empty string when `None`.
pub(crate) fn bytes_opt(value: Option<&i64>) -> String {
    value.copied().map_or_else(String::new, bytes)
}

/// Renders a 0..=100 percentage as a whole-number percent (`100%`, `82%`).
pub(crate) fn percent(value: f64) -> String {
    format!("{value:.0}%")
}

/// Renders a unicode progress bar of `width` cells from a 0..=1 `fraction`
/// (filled `█`, empty `░`). Values outside 0..=1 are clamped.
pub(crate) fn bar(fraction: f64, width: usize) -> String {
    let f = fraction.clamp(0.0, 1.0);
    let mut s = String::new();
    for i in 0..width {
        let upper = to_f64(i.saturating_add(1)) / to_f64(width.max(1));
        if f >= upper {
            s.push('█');
        } else {
            s.push('░');
        }
    }
    s
}

/// Groups an integer's digits in threes (`233888` → `233,888`).
pub(crate) fn thousands(value: i64) -> String {
    let digits = value.unsigned_abs().to_string();
    let mut out = String::new();
    let mut since: u8 = 0;
    for ch in digits.chars().rev() {
        if since == 3 {
            out.push(',');
            since = 0;
        }
        out.push(ch);
        since = since.saturating_add(1);
    }
    let grouped: String = out.chars().rev().collect();
    if value < 0 {
        format!("-{grouped}")
    } else {
        grouped
    }
}

/// Turns a Rust Debug enum name into a human label: inserts a space at each
/// lower→upper boundary and upper-cases the first letter
/// (`televisionRaw` → `Television Raw`, `Continuing` → `Continuing`).
pub(crate) fn humanize_enum(debug: &str) -> String {
    let mut spaced = String::new();
    let mut prev_lower = false;
    for ch in debug.chars() {
        if ch.is_uppercase() && prev_lower {
            spaced.push(' ');
        }
        spaced.push(ch);
        prev_lower = ch.is_lowercase() || ch.is_ascii_digit();
    }
    let mut chars = spaced.chars();
    match chars.next() {
        Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
        None => spaced,
    }
}

/// Renders a timestamp's date only, in UTC
/// (`2026-01-14T04:29:53Z` → `2026-01-14`); empty when absent.
pub(crate) fn date_opt(value: Option<&jiff::Timestamp>) -> String {
    value.map_or_else(String::new, |dt| dt.strftime("%Y-%m-%d").to_string())
}

/// Renders an instant in **local** time as `YYYY-MM-DD HH:MM`.
fn datetime(dt: &jiff::Timestamp) -> String {
    local_format(dt, "%Y-%m-%d %H:%M")
}

/// The time zone table cells show instants in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Zone {
    /// The process's local time zone.
    Local,
    /// UTC.
    Utc,
}

impl Zone {
    /// UTC when `TZ` names it, so a caller's environment decides the zone even
    /// when it is not the process's own; otherwise local time.
    pub(crate) fn from_env(env: &impl sonarr_core::env::Env) -> Self {
        match env
            .get("TZ")
            .as_deref()
            .map(|tz| tz.trim_start_matches(':'))
        {
            Some("UTC" | "UTC0" | "Etc/UTC" | "Etc/UCT" | "UCT" | "Zulu" | "Etc/Zulu") => Self::Utc,
            _ => Self::Local,
        }
    }
}

std::thread_local! {
    static ZONE: std::cell::Cell<Zone> = const { std::cell::Cell::new(Zone::Local) };
}

/// Runs `render` with instants shown in `zone`. Cells are built deep inside
/// views that take no context, so the zone travels with the rendering thread.
pub(crate) fn in_zone<R>(zone: Zone, render: impl FnOnce() -> R) -> R {
    struct Restore(Zone);
    impl Drop for Restore {
        fn drop(&mut self) {
            ZONE.set(self.0);
        }
    }
    let _restore = Restore(ZONE.replace(zone));
    render()
}

/// Formats an instant in the zone [`in_zone`] set.
fn local_format(dt: &jiff::Timestamp, format: &str) -> String {
    let zone = match ZONE.get() {
        Zone::Utc => jiff::tz::TimeZone::UTC,
        Zone::Local => jiff::tz::TimeZone::system(),
    };
    dt.to_zoned_datetime(zone).strftime(format).to_string()
}

/// [`datetime`] for a generated `Option` field; empty when `None`.
pub(crate) fn datetime_opt(value: Option<&jiff::Timestamp>) -> String {
    value.map_or_default(datetime)
}

/// Renders an instant in local time as `YYYY-MM-DD HH:MM:SS`; empty when absent.
pub(crate) fn datetime_secs_opt(value: Option<&jiff::Timestamp>) -> String {
    value.map_or_else(String::new, |dt| local_format(dt, "%Y-%m-%d %H:%M:%S"))
}

/// Renders a timestamp as RFC 3339 (`2026-01-14T04:29:53Z`) for the raw
/// csv/json-adjacent branches, with any fraction of a second dropped; empty
/// when `None`.
pub(crate) fn rfc3339_opt(value: Option<&jiff::Timestamp>) -> String {
    value.map_or_else(String::new, |dt| format!("{dt:.0}"))
}

/// Converts an `f64` byte count to a humanized IEC byte string (`2.96 GiB`).
/// Negative values and NaN show as 0 B.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a float-to-integer `as` saturates: NaN and negatives become 0, values past u64::MAX become u64::MAX, and only a fraction of a byte is dropped"
)]
fn bytes_f64(value: f64) -> String {
    let n = value as u64;
    ByteSize::b(n).display().iec().to_string()
}

/// [`bytes_f64`] for an `Option<f64>` field (e.g. `QueueResource::size`);
/// empty when `None`.
pub(crate) fn bytes_opt_f64(value: Option<&f64>) -> String {
    value.copied().map_or_else(String::new, bytes_f64)
}

/// Renders a delay-profile order, showing the `i32::MAX` "evaluate last"
/// sentinel as `last`. Table-only; csv/json keep the raw sentinel.
pub(crate) fn order_or_last(value: Option<&i32>) -> String {
    match value {
        Some(n) if *n == i32::MAX => "last".to_string(),
        Some(n) => n.to_string(),
        None => String::new(),
    }
}

/// Renders a quality-definition max size, showing a missing one (Sonarr sends
/// `null` for no upper bound) as `unlimited`. Table-only; csv/json keep the
/// raw empty cell.
pub(crate) fn size_or_unlimited(value: Option<&f64>) -> String {
    value.map_or_else(|| "unlimited".to_string(), ToString::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn in_zone_restores_the_previous_zone() {
        in_zone(Zone::Utc, || {
            in_zone(Zone::Local, || ());
            assert_eq!(ZONE.get(), Zone::Utc);
        });
        assert_eq!(ZONE.get(), Zone::Local);
    }

    #[test]
    fn tz_names_for_utc_select_utc() {
        use sonarr_core::env::MapEnv;
        for tz in ["UTC", ":UTC", "Etc/UTC", "UTC0"] {
            assert_eq!(
                Zone::from_env(&MapEnv::new().with("TZ", tz)),
                Zone::Utc,
                "{tz}"
            );
        }
        for env in [MapEnv::new(), MapEnv::new().with("TZ", "Europe/Paris")] {
            assert_eq!(Zone::from_env(&env), Zone::Local);
        }
    }

    #[test]
    fn bytes_humanizes_iec() {
        assert_eq!(bytes(0), "0 B");
        assert_eq!(bytes(900), "900 B");
        assert_eq!(bytes(60_544_109_029), "56.4 GiB");
        assert_eq!(bytes(187_289_930_092), "174.4 GiB");
        assert_eq!(bytes(-5), "0 B");
    }

    #[test]
    fn bytes_opt_variants() {
        assert_eq!(bytes_opt(Some(0).as_ref()), "0 B");
        assert_eq!(bytes_opt(None.as_ref()), "");
    }

    #[test]
    fn bytes_opt_f64_variants() {
        // Large value humanizes into GiB (3_173_745_950.0 ≈ 2.96 GiB).
        assert!(bytes_opt_f64(Some(3_173_745_950.0).as_ref()).ends_with("GiB"));
        // Negative values clamp to 0.
        assert_eq!(bytes_opt_f64(Some(-5.0).as_ref()), "0 B");
        // None yields an empty string.
        assert_eq!(bytes_opt_f64(None.as_ref()), "");
    }

    #[test]
    fn percent_rounds_to_whole() {
        assert_eq!(percent(100.0), "100%");
        assert_eq!(percent(82.4), "82%");
        assert_eq!(percent(0.0), "0%");
    }

    #[test]
    fn bar_fills_proportionally_and_clamps() {
        assert_eq!(bar(1.0, 10), "██████████");
        assert_eq!(bar(0.0, 10), "░░░░░░░░░░");
        assert_eq!(bar(0.5, 10), "█████░░░░░");
        assert_eq!(bar(2.0, 4), "████");
        assert_eq!(bar(-1.0, 4), "░░░░");
        assert_eq!(bar(0.5, 0), "");
    }

    #[test]
    fn thousands_groups_digits() {
        assert_eq!(thousands(0), "0");
        assert_eq!(thousands(233_888), "233,888");
        assert_eq!(thousands(1_000_000), "1,000,000");
        assert_eq!(thousands(-12_345), "-12,345");
    }

    #[test]
    fn humanize_enum_splits_and_titlecases() {
        assert_eq!(humanize_enum("Ended"), "Ended");
        assert_eq!(humanize_enum("Continuing"), "Continuing");
        assert_eq!(humanize_enum("televisionRaw"), "Television Raw");
        assert_eq!(humanize_enum("webRip"), "Web Rip");
        assert_eq!(humanize_enum(""), "");
    }

    fn ts(raw: &str) -> jiff::Timestamp {
        raw.parse().unwrap()
    }

    #[test]
    fn date_opt_renders_date_only() {
        assert_eq!(
            date_opt(Some(ts("2026-01-14T04:29:53Z")).as_ref()),
            "2026-01-14"
        );
        assert_eq!(date_opt(None.as_ref()), "");
    }

    #[test]
    fn datetime_shapes_and_empties() {
        // Instant → local "YYYY-MM-DD HH:MM" (16 chars; don't assert the
        // tz-dependent value, only the shape).
        let s = datetime_opt(Some(ts("2026-01-14T04:29:53Z")).as_ref());
        assert_eq!(s.len(), 16);
        assert_eq!(s.chars().nth(4), Some('-'));
        assert_eq!(s.chars().nth(10), Some(' '));
        assert_eq!(s.chars().nth(13), Some(':'));
        assert_eq!(datetime_opt(None.as_ref()), "");
    }

    #[test]
    fn rfc3339_round_trips_utc_as_z() {
        assert_eq!(
            rfc3339_opt(Some(ts("2026-01-14T04:29:53Z")).as_ref()),
            "2026-01-14T04:29:53Z"
        );
        assert_eq!(rfc3339_opt(None.as_ref()), "");
    }

    #[test]
    fn order_or_last_decodes_sentinel() {
        assert_eq!(order_or_last(Some(i32::MAX).as_ref()), "last");
        assert_eq!(order_or_last(Some(3).as_ref()), "3");
        assert_eq!(order_or_last(None.as_ref()), "");
    }

    #[test]
    fn size_or_unlimited_decodes_null() {
        assert_eq!(size_or_unlimited(Some(35.0).as_ref()), "35");
        assert_eq!(size_or_unlimited(None.as_ref()), "unlimited");
    }
}

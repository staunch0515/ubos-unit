//! The node's clock (PH-1 step 18b, DEC-079): the system clock, or in the `dev` preset a
//! test clock that an operator sets or advances through `/api/v1/admin/clock`, so that
//! scenarios over UBTP can let time pass (SCN-006, SCN-007). The kernel clock of every VAE,
//! the became-effective timers, the schedule evaluation and the event-log sweep follow it;
//! sessions, leases and the job queue keep the system clock.

use std::sync::Mutex;
use ubos_dvm::types::BpaError;

/// The fixed instant of the test clock, if set.
static TEST_NOW: Mutex<Option<String>> = Mutex::new(None);

fn system_now() -> chrono::DateTime<chrono::Utc> {
    chrono::DateTime::<chrono::Utc>::from(std::time::SystemTime::now())
}

/// The current instant of the node.
pub fn now() -> chrono::DateTime<chrono::Utc> {
    let fixed = TEST_NOW.lock().ok().and_then(|g| g.clone());
    fixed
        .and_then(|t| ubos_dvm::types::time::parse_instant(&t).ok())
        .unwrap_or_else(system_now)
}

/// The current instant of the node, canonical text (STD-TIME-001).
pub fn now_text() -> String {
    ubos_dvm::types::time::format_instant(&now())
}

/// Whether the test clock is set.
pub fn is_test() -> bool {
    TEST_NOW.lock().map(|g| g.is_some()).unwrap_or(false)
}

/// An instant in the canonical form of STD-TIME-001 (UTC, microseconds), from that form or
/// from any RFC 3339 instant: `2027-01-01T00:00:00Z`, a fraction of any length up to
/// microseconds, or an offset such as `+02:00` (finding SV-8 of PH-2 step 22, DEC-124).
/// A fraction finer than a microsecond is refused, since the clock would not keep it.
pub fn canonical(t: &str) -> Result<String, BpaError> {
    if let Ok(i) = ubos_dvm::types::time::parse_instant(t) {
        return Ok(ubos_dvm::types::time::format_instant(&i));
    }
    let invalid = || {
        BpaError::with_details(
            "MODEL.INVALID_VALUE",
            serde_json::json!({"reason": "an instant is RFC 3339 with at most microseconds", "value": t}),
        )
    };
    let parsed = chrono::DateTime::parse_from_rfc3339(t).map_err(|_| invalid())?;
    let utc = parsed.with_timezone(&chrono::Utc);
    if chrono::Timelike::nanosecond(&utc) % 1_000 != 0 {
        return Err(invalid());
    }
    Ok(ubos_dvm::types::time::format_instant(&utc))
}

/// Set the test clock to an instant (canonical or RFC 3339, [`canonical`]), or return to
/// the system clock with `None`.
pub fn set(at: Option<&str>) -> Result<(), BpaError> {
    let t = match at {
        Some(t) => Some(canonical(t)?),
        None => None,
    };
    if let Ok(mut g) = TEST_NOW.lock() {
        *g = t;
    }
    Ok(())
}

/// Advance the test clock by `<n>d|h|m|s` (from the current instant when it is not set).
pub fn advance(by: &str) -> Result<String, BpaError> {
    let invalid = || BpaError::new("MODEL.INVALID_VALUE", "advance is <n>d|h|m|s");
    let (n, unit) = by.split_at(by.len().saturating_sub(1));
    let n: i64 = n.parse().map_err(|_| invalid())?;
    let secs = match unit {
        "d" => n * 86_400,
        "h" => n * 3_600,
        "m" => n * 60,
        "s" => n,
        _ => return Err(invalid()),
    };
    if secs < 0 {
        return Err(BpaError::new(
            "MODEL.INVALID_VALUE",
            "the clock only advances",
        ));
    }
    let t = ubos_dvm::types::time::format_instant(
        &(now() + ubos_dvm::types::time::Duration::seconds(secs)),
    );
    set(Some(&t))?;
    Ok(t)
}

/// The kernel clock of a VAE (CTR-002 `clock.now`).
pub struct NodeClock;

impl ubos_dvm::host::Clock for NodeClock {
    fn now(&self) -> String {
        now_text()
    }
}

#[cfg(test)]
mod tests {
    use super::canonical;

    /// SV-8: the test clock takes RFC 3339 instants in general and keeps the canonical
    /// form.
    #[test]
    fn rfc_3339_instants_are_canonical() {
        for (given, want) in [
            ("2027-01-01T00:00:00.000000Z", "2027-01-01T00:00:00.000000Z"),
            ("2027-01-01T00:00:00Z", "2027-01-01T00:00:00.000000Z"),
            ("2027-01-01T00:00:00.5Z", "2027-01-01T00:00:00.500000Z"),
            ("2027-01-01T02:00:00+02:00", "2027-01-01T00:00:00.000000Z"),
            ("2027-01-01t00:00:00z", "2027-01-01T00:00:00.000000Z"),
            (
                "2026-12-31T19:00:00.123456-05:00",
                "2027-01-01T00:00:00.123456Z",
            ),
        ] {
            assert_eq!(canonical(given).expect(given), want, "{given}");
        }
        for bad in [
            "2027-01-01",
            "2027-01-01 00:00:00",
            "2027-01-01T00:00:00",
            "2027-01-01T00:00:00.1234567Z",
            "tomorrow",
        ] {
            let e = canonical(bad).expect_err(bad);
            assert_eq!(e.code, "MODEL.INVALID_VALUE", "{bad}");
        }
    }
}

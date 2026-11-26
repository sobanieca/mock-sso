//! UTC timestamps: seconds since the epoch, ISO 8601 for SAML and the
//! ASN.1 times of the certificate.

use std::time::{SystemTime, UNIX_EPOCH};

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

/// (year, month, day, hour, minute, second) of a unix time.
fn civil(seconds: u64) -> (i64, u32, u32, u32, u32, u32) {
    let days = (seconds / 86_400) as i64;
    let rest = seconds % 86_400;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let mp = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (
        year,
        month,
        day,
        (rest / 3600) as u32,
        (rest % 3600 / 60) as u32,
        (rest % 60) as u32,
    )
}

/// `2026-11-26T14:31:05Z`
pub fn iso(seconds: u64) -> String {
    let (year, month, day, hour, minute, second) = civil(seconds);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

/// ASN.1 `UTCTime` (`YYMMDDHHMMSSZ`) before 2050, else `GeneralizedTime`,
/// as RFC 5280 asks. Returns the tag and the text.
pub fn asn1(seconds: u64) -> (u8, String) {
    let (year, month, day, hour, minute, second) = civil(seconds);
    if year < 2050 {
        (
            0x17,
            format!(
                "{:02}{month:02}{day:02}{hour:02}{minute:02}{second:02}Z",
                year % 100
            ),
        )
    } else {
        (
            0x18,
            format!("{year:04}{month:02}{day:02}{hour:02}{minute:02}{second:02}Z"),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_utc_times() {
        assert_eq!(iso(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso(1_795_703_465), "2026-11-26T14:31:05Z");
        assert_eq!(iso(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(asn1(1_795_703_465), (0x17, "261126143105Z".to_string()));
        assert_eq!(asn1(2_556_143_999).0, 0x18);
    }
}

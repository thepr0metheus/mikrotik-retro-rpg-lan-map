//! Times as the map writes and reads them: Python's `isoformat(timespec="seconds")` of a UTC moment, and Docker's moments with their
//! nanoseconds — the one reading serves both, as `docker_time` did.

use regex::Regex;
use std::sync::LazyLock;

/// A moment as Docker and the map write it: `2026-09-27T11:10:37.123456789Z`, `2026-09-27T11:10:37+00:00`, or with no zone, which is UTC.
static MOMENT: LazyLock<Regex> = LazyLock::new(|| {
    #[allow(clippy::unwrap_used, reason = "a literal pattern, checked by the tests")]
    Regex::new(r"^([0-9]{4})-([0-9]{2})-([0-9]{2})T([0-9]{2}):([0-9]{2}):([0-9]{2})(?:\.([0-9]+))?(Z|[+-][0-9]{2}:[0-9]{2})?$")
        .unwrap()
});

/// A moment on the UTC calendar, to the second.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct UtcTime {
    year: i64,
    month: u32,
    day: u32,
    hour: u32,
    minute: u32,
    second: u32,
}

impl UtcTime {
    /// The moment `seconds` after the epoch, the part of a second dropped, as `isoformat(timespec="seconds")` drops it.
    fn of(seconds: f64) -> Self {
        let whole = seconds.floor() as i64;
        let (year, month, day) = Self::civil_from_days(whole.div_euclid(86_400));
        let second_of_day = whole.rem_euclid(86_400);
        Self {
            year,
            month,
            day,
            hour: (second_of_day / 3600) as u32,
            minute: (second_of_day / 60 % 60) as u32,
            second: (second_of_day % 60) as u32,
        }
    }

    /// Seconds since the epoch: `calendar.timegm`.
    fn epoch(&self) -> i64 {
        Self::days_from_civil(self.year, self.month, self.day) * 86_400
            + i64::from(self.hour) * 3600
            + i64::from(self.minute) * 60
            + i64::from(self.second)
    }

    /// Whether the fields name a moment that is on the calendar: `fromisoformat` refuses the rest. Midnight may be written as the end of the
    /// day before, 24:00:00, as `fromisoformat` takes it; the fraction of such a moment is the caller's to check.
    fn is_real(&self) -> bool {
        let long = matches!(self.month, 1 | 3 | 5 | 7 | 8 | 10 | 12);
        let leap = self.year % 4 == 0 && (self.year % 100 != 0 || self.year % 400 == 0);
        let days = if self.month == 2 {
            28 + u32::from(leap)
        } else if long {
            31
        } else {
            30
        };
        (1..=12).contains(&self.month)
            && (1..=days).contains(&self.day)
            && (self.hour < 24 || (self.hour == 24 && self.minute == 0 && self.second == 0))
            && self.minute < 60
            && self.second < 60
    }

    /// Days since the epoch as (year, month, day): Howard Hinnant's `civil_from_days`.
    fn civil_from_days(days: i64) -> (i64, u32, u32) {
        let shifted = days + 719_468;
        let era = shifted.div_euclid(146_097);
        let day_of_era = shifted.rem_euclid(146_097);
        let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
        let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let shifted_month = (5 * day_of_year + 2) / 153;
        let day = (day_of_year - (153 * shifted_month + 2) / 5 + 1) as u32;
        let month = if shifted_month < 10 { shifted_month + 3 } else { shifted_month - 9 } as u32;
        (year_of_era + era * 400 + i64::from(month <= 2), month, day)
    }

    /// (year, month, day) as days since the epoch: `days_from_civil`.
    fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
        let year = if month <= 2 { year - 1 } else { year };
        let era = year.div_euclid(400);
        let year_of_era = year.rem_euclid(400);
        let shifted_month = i64::from(if month > 2 { month - 3 } else { month + 9 });
        let day_of_year = (153 * shifted_month + 2) / 5 + i64::from(day) - 1;
        let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
        era * 146_097 + day_of_era - 719_468
    }
}

/// The forms a time is written in.
pub struct Iso;

impl Iso {
    /// `2026-09-21T14:13:20+00:00`: how the map writes a moment — a snapshot's `taken`, a name's `seen`, a card's stamp.
    pub fn utc(seconds: f64) -> String {
        let at = UtcTime::of(seconds);
        format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}+00:00", at.year, at.month, at.day, at.hour, at.minute, at.second)
    }

    /// The seconds of a moment written by the map or by Docker, to the microsecond, as `docker_time` read it; `None` when the text is no
    /// moment — nothing, another form, or a day that is not on the calendar.
    pub fn read(text: &str) -> Option<f64> {
        let found = MOMENT.captures(text)?;
        let number = |at: usize| found.get(at).and_then(|part| part.as_str().parse::<u32>().ok());
        let at = UtcTime {
            year: i64::from(number(1)?),
            month: number(2)?,
            day: number(3)?,
            hour: number(4)?,
            minute: number(5)?,
            second: number(6)?,
        };
        if !at.is_real() {
            return None;
        }
        // Microseconds: Python keeps six digits of a fraction, and Docker writes nine.
        let fraction = found.get(7).map_or("", |part| part.as_str());
        let micro = format!("{fraction:0<6}").get(..6).and_then(|six| six.parse::<u32>().ok())?;
        if at.hour == 24 && micro > 0 {
            return None;
        }
        let shift = match found.get(8).map(|zone| zone.as_str()) {
            None | Some("Z") => 0,
            Some(zone) => Self::offset(zone)?,
        };
        Some((at.epoch() - shift) as f64 + f64::from(micro) / 1_000_000.0)
    }

    /// A zone's offset from UTC in seconds: `+02:00` is 7200. Python refuses one of a day or more.
    fn offset(zone: &str) -> Option<i64> {
        let sign = if zone.starts_with('-') { -1 } else { 1 };
        let hours: i64 = zone.get(1..3)?.parse().ok()?;
        let minutes: i64 = zone.get(4..6)?.parse().ok()?;
        (hours < 24 && minutes < 60).then_some(sign * (hours * 3600 + minutes * 60))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_moment_is_written_as_python_writes_it() {
        // Each as python3.14 gives `datetime.fromtimestamp(s, timezone.utc).isoformat(timespec="seconds")`.
        assert_eq!(Iso::utc(1_790_000_000.9), "2026-09-21T14:13:20+00:00");
        assert_eq!(Iso::utc(0.0), "1970-01-01T00:00:00+00:00");
        assert_eq!(Iso::utc(951_825_600.0), "2000-02-29T12:00:00+00:00");
    }

    #[test]
    fn a_moment_is_read_back_in_every_form_it_comes_in() {
        // Each as python3.14 gives `docker_time(text).timestamp()`.
        for (text, seconds) in [
            ("2026-09-21T14:13:20+00:00", 1_790_000_000.0),
            ("2026-09-21T14:13:20Z", 1_790_000_000.0),
            ("2026-09-21T14:13:20", 1_790_000_000.0),
            ("2026-09-21T16:13:20+02:00", 1_790_000_000.0),
            ("2026-09-21T09:13:20-05:00", 1_790_000_000.0),
            ("2026-09-21T14:13:20.123456789Z", 1_790_000_000.123_456),
            ("2026-09-21T14:13:20.5Z", 1_790_000_000.5),
            ("2000-02-29T12:00:00Z", 951_825_600.0),
            ("2026-09-21T24:00:00.000000Z", 1_790_035_200.0),
            ("2026-12-31T24:00:00Z", 1_798_761_600.0),
            ("2026-09-21T14:13:20+23:59", 1_789_913_660.0),
            ("2026-09-21T14:13:20.0000001Z", 1_790_000_000.0),
        ] {
            assert_eq!(Iso::read(text), Some(seconds), "{text}");
        }
        assert_eq!(Iso::read(&Iso::utc(1_790_000_000.0)), Some(1_790_000_000.0));
    }

    #[test]
    fn what_is_no_moment_is_none() {
        for bad in [
            "",
            "2026-09-21",
            "2026-13-01T00:00:00Z",
            "2026-02-30T00:00:00Z",
            "2026-09-21T24:00:00.5Z",
            "2026-09-21T24:00:01Z",
            "2026-09-21 14:13:20Z",
            "2026-09-21T14:13:20+0200",
            "2026-09-21T14:13:20+24:00",
            "2026-09-21T14:13:20.Z",
            " 2026-09-21T14:13:20Z",
        ] {
            assert_eq!(Iso::read(bad), None, "{bad}");
        }
    }
}

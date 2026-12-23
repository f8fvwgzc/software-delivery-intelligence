//! Numbers, times and sizes as text, the same everywhere. An unknown value is an en dash.

use chrono::{DateTime, Datelike as _, Local, TimeDelta, Utc};
use gpui::SharedString;

/// What stands for something that is not known.
pub const NONE: &str = "–";

/// `1,234,567`.
pub fn number(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (ix, digit) in digits.chars().enumerate() {
        if ix > 0 && (digits.len() - ix).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    if n < 0 { format!("-{out}") } else { out }
}

/// `1 commit`, `2 commits`, `3 dependencies`.
pub fn counted(n: impl TryInto<i64>, one: &str) -> String {
    let n = n.try_into().unwrap_or(i64::MAX);
    if n == 1 {
        return format!("1 {one}");
    }
    let many = match one.strip_suffix('y') {
        Some(stem) if !stem.ends_with(['a', 'e', 'o', 'u']) => format!("{stem}ies"),
        _ if one.ends_with(['s', 'x']) || one.ends_with("ch") || one.ends_with("sh") => format!("{one}es"),
        _ => format!("{one}s"),
    };
    format!("{} {many}", number(n))
}

/// `0.4` as `40%`; the share, not the hundredfold.
pub fn percent(share: f64) -> String {
    if share.is_finite() {
        format!("{:.0}%", share * 100.)
    } else {
        NONE.into()
    }
}

/// `1.5 MB`, in thousands of 1,024.
pub fn bytes(n: i64) -> String {
    let mut size = n as f64;
    for unit in ["B", "KB", "MB", "GB"] {
        if size.abs() < 1024. {
            return if unit == "B" || size >= 100. {
                format!("{size:.0} {unit}")
            } else {
                format!("{size:.1} {unit}")
            };
        }
        size /= 1024.;
    }
    format!("{size:.1} TB")
}

/// `$12`, `$0.40`.
pub fn dollars(amount: f64) -> String {
    if !amount.is_finite() {
        NONE.into()
    } else if amount.fract().abs() < 0.005 || amount.abs() >= 100. {
        format!("${}", number(amount.round() as i64))
    } else {
        format!("${amount:.2}")
    }
}

/// A length of time: `850 ms`, `12 s`, `3 m 05 s`, `2 h 10 m`, `4 d 2 h`.
pub fn duration(time: TimeDelta) -> String {
    let ms = time.num_milliseconds().max(0);
    let s = ms / 1000;
    match s {
        0 if ms > 0 => format!("{ms} ms"),
        0..60 => format!("{s} s"),
        60..3_600 => format!("{} m {:02} s", s / 60, s % 60),
        3_600..86_400 => format!("{} h {:02} m", s / 3_600, s % 3_600 / 60),
        _ => format!("{} d {} h", s / 86_400, s % 86_400 / 3_600),
    }
}

/// How long something took; to now while it is not over.
pub fn took(from: DateTime<Utc>, to: Option<DateTime<Utc>>) -> String {
    duration(to.unwrap_or_else(Utc::now) - from)
}

/// `just now`, `5 min ago`, `3 h ago`, `yesterday`, `4 days ago`, then the day.
pub fn ago(at: DateTime<Utc>) -> SharedString {
    ago_at(at, Utc::now()).into()
}

fn ago_at(at: DateTime<Utc>, now: DateTime<Utc>) -> String {
    if at.timestamp() <= 0 {
        return NONE.into();
    }
    let ahead = at > now + TimeDelta::seconds(60);
    let time = if ahead { at - now } else { now - at };
    let words = match time.num_seconds() {
        ..60 => return "just now".into(),
        s @ 60..3_600 => format!("{} min", s / 60),
        s @ 3_600..86_400 => format!("{} h", s / 3_600),
        s @ 86_400..604_800 if s < 172_800 && !ahead => return "yesterday".into(),
        s @ 86_400..604_800 => counted(s / 86_400, "day"),
        _ => return day(at),
    };
    if ahead {
        format!("in {words}")
    } else {
        format!("{words} ago")
    }
}

/// `Dec 3`, or `Dec 3, 2025` in another year.
pub fn day(at: DateTime<Utc>) -> String {
    let at = at.with_timezone(&Local);
    let format = if at.year() == Local::now().year() {
        "%b %-d"
    } else {
        "%b %-d, %Y"
    };
    at.format(format).to_string()
}

/// The whole of it, for tooltips: `Dec 3, 2026 at 14:32:05`.
pub fn when(at: DateTime<Utc>) -> SharedString {
    if at.timestamp() <= 0 {
        return NONE.into();
    }
    at.with_timezone(&Local)
        .format("%b %-d, %Y at %H:%M:%S")
        .to_string()
        .into()
}

/// `14:32:05`, for logs.
pub fn clock(at: DateTime<Utc>) -> String {
    at.with_timezone(&Local).format("%H:%M:%S").to_string()
}

/// The first seven of a commit.
pub fn sha(sha: &str) -> SharedString {
    if sha.is_empty() {
        NONE.into()
    } else {
        sha.chars().take(7).collect::<String>().into()
    }
}

/// `text`, or the dash when there is none.
pub fn or_none(text: &str) -> SharedString {
    if text.trim().is_empty() {
        NONE.into()
    } else {
        text.to_owned().into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_grouped_and_nouns_counted() {
        assert_eq!(number(1_234_567), "1,234,567");
        assert_eq!(number(-1_000), "-1,000");
        assert_eq!(number(0), "0");
        for (n, one, words) in [
            (1, "commit", "1 commit"),
            (0, "commit", "0 commits"),
            (1200, "dependency", "1,200 dependencies"),
            (2, "day", "2 days"),
            (3, "patch", "3 patches"),
            (2, "alias", "2 aliases"),
        ] {
            assert_eq!(counted(n, one), words);
        }
    }

    #[test]
    fn sizes_shares_and_money() {
        assert_eq!(bytes(512), "512 B");
        assert_eq!(bytes(1536), "1.5 KB");
        assert_eq!(bytes(200 * 1024 * 1024), "200 MB");
        assert_eq!(percent(0.404), "40%");
        assert_eq!(dollars(12.), "$12");
        assert_eq!(dollars(0.4), "$0.40");
        assert_eq!(dollars(1234.4), "$1,234");
    }

    #[test]
    fn time_is_as_coarse_as_it_is_far() {
        let now = Utc::now();
        let past = |s| ago_at(now - TimeDelta::seconds(s), now);
        assert_eq!(past(5), "just now");
        assert_eq!(past(600), "10 min ago");
        assert_eq!(past(7_300), "2 h ago");
        assert_eq!(past(100_000), "yesterday");
        assert_eq!(past(300_000), "3 days ago");
        assert_eq!(ago_at(now + TimeDelta::seconds(7_300), now), "in 2 h");
        assert_eq!(ago_at(DateTime::default(), now), NONE);
        assert_eq!(duration(TimeDelta::milliseconds(850)), "850 ms");
        assert_eq!(duration(TimeDelta::seconds(185)), "3 m 05 s");
        assert_eq!(duration(TimeDelta::seconds(90_000)), "1 d 1 h");
    }

    #[test]
    fn a_commit_is_seven_letters() {
        assert_eq!(sha("0123456789abcdef"), "0123456");
        assert_eq!(sha(""), NONE);
        assert_eq!(or_none("  "), NONE);
    }
}

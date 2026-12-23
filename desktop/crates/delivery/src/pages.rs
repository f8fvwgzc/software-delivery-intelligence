//! Long lists: the server gives them out fifty at a time, newest first.

use chrono::{DateTime, Utc};
use sdi_client::Result;

/// Rows of one answer, and what "Show earlier" adds.
pub const PAGE: usize = 50;

/// The newest `rows`, asked for page by page. One answer for the whole list, so that a change
/// refreshes every row of it and not the first page only.
pub fn newest<T>(
    rows: usize,
    at: impl Fn(&T) -> DateTime<Utc>,
    page: impl Fn(Option<DateTime<Utc>>) -> Result<Vec<T>>,
) -> Result<Vec<T>> {
    let mut list = page(None)?;
    let mut last = list.len();
    while last == PAGE && list.len() < rows {
        let next = page(list.last().map(&at))?;
        last = next.len();
        list.extend(next);
    }
    Ok(list)
}

/// Whether there may be more than the `listed` rows of [`newest`].
pub fn has_more(listed: usize) -> bool {
    listed > 0 && listed.is_multiple_of(PAGE)
}

#[cfg(test)]
mod tests {
    use chrono::TimeDelta;

    use super::*;

    /// A server with `n` rows, one a second.
    fn server(n: i64) -> impl Fn(Option<DateTime<Utc>>) -> Result<Vec<DateTime<Utc>>> {
        move |before| {
            let start = DateTime::default();
            let all = (0..n).rev().map(|s| start + TimeDelta::seconds(s));
            Ok(all.filter(|at| before.is_none_or(|b| *at < b)).take(PAGE).collect())
        }
    }

    #[test]
    fn pages_are_joined_until_there_are_enough_or_no_more() {
        for (there, wanted, got) in [
            (10, 50, 10),
            (120, 50, 50),
            (120, 100, 100),
            (120, 150, 120),
            (0, 50, 0),
        ] {
            let list = newest(wanted, |at| *at, server(there)).unwrap();
            assert_eq!(list.len(), got, "{wanted} of {there}");
            assert!(list.windows(2).all(|w| w[0] > w[1]), "newest first, none twice");
            assert_eq!(has_more(got), got > 0 && got % PAGE == 0);
        }
    }
}

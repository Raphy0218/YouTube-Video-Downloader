//! Periodic channel-check scheduling helpers.

use crate::types::ChannelRegistration;
use chrono::{DateTime, Duration, Utc};

pub fn next_check_time(interval_hours: u32, from: DateTime<Utc>) -> DateTime<Utc> {
    from + Duration::hours(interval_hours.max(1) as i64)
}

fn parse_rfc3339(s: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(s)
        .ok()
        .map(|dt| dt.with_timezone(&Utc))
}

/// Ids of enabled registrations whose next check is due at `now`.
/// A registration that has never been checked is due immediately.
pub fn due_registrations(channels: &[ChannelRegistration], now: DateTime<Utc>) -> Vec<String> {
    let mut due = Vec::new();
    for reg in channels {
        if !reg.enabled {
            continue;
        }
        let is_due = match &reg.next_check_at {
            Some(next) => match parse_rfc3339(next) {
                Some(next) => next <= now,
                None => true,
            },
            None => match &reg.last_checked_at {
                Some(last) => match parse_rfc3339(last) {
                    Some(last) => next_check_time(reg.interval_hours, last) <= now,
                    None => true,
                },
                None => true,
            },
        };
        if is_due {
            due.push(reg.id.clone());
        }
    }
    due
}

/// Mark a registration as checked now and schedule the next check.
pub fn mark_checked(reg: &mut ChannelRegistration, now: DateTime<Utc>) {
    reg.last_checked_at = Some(now.to_rfc3339_opts(chrono::SecondsFormat::Secs, true));
    reg.next_check_at = Some(
        next_check_time(reg.interval_hours, now).to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
    );
}

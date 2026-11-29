//! Timers and reminders. Both are one-line commands; a timer is a thread that
//! fires once, a reminder is a row in SQLite that a small ticker watches.

use chrono::{Datelike, Local, NaiveDate, NaiveDateTime, NaiveTime, TimeZone};

#[derive(Debug, Clone)]
pub struct Duration {
    pub seconds: u64,
    pub human: String,
}

/// Accepts `10m`, `90s`, `1h30m`, `1h 30m`, and bare seconds.
pub fn parse_duration(input: &str) -> Option<Duration> {
    let text = input.trim().to_lowercase();
    if text.is_empty() {
        return None;
    }
    let mut total: u64 = 0;
    let mut number = String::new();
    let mut saw_unit = false;
    let mut unit = 's';

    let flush = |total: &mut u64, number: &mut String, unit: char| -> bool {
        let Ok(value) = number.parse::<u64>() else {
            return false;
        };
        let factor = match unit {
            's' => 1,
            'm' => 60,
            'h' => 3600,
            _ => return false,
        };
        *total += value * factor;
        number.clear();
        true
    };

    for ch in text.chars() {
        if ch.is_ascii_digit() {
            number.push(ch);
        } else if matches!(ch, 's' | 'm' | 'h') {
            if number.is_empty() {
                return None;
            }
            unit = ch;
            if !flush(&mut total, &mut number, unit) {
                return None;
            }
            saw_unit = true;
        } else if ch == ' ' || ch == ':' {
            continue;
        } else {
            return None;
        }
    }
    if !number.is_empty() {
        // A bare number means seconds.
        if !flush(&mut total, &mut number, if saw_unit { unit } else { 's' }) {
            return None;
        }
    }
    if total == 0 {
        return None;
    }

    let human = if total % 3600 == 0 && total >= 3600 {
        let hours = total / 3600;
        if hours == 1 { "1-hour".to_string() } else { format!("{hours}-hour") }
    } else if total % 60 == 0 && total >= 60 {
        let minutes = total / 60;
        if minutes == 1 { "1-minute".to_string() } else { format!("{minutes}-minute") }
    } else if total == 1 {
        "1-second".to_string()
    } else {
        format!("{total}-second")
    };
    Some(Duration { seconds: total, human })
}

/// Accepts `18:00`, `9:30pm`, `2026-12-01 09:00`, and `dec 25 18:00`.
pub fn parse_due(input: &str) -> Option<(i64, String)> {
    let text = input.trim();
    let now = Local::now();

    // Split the time from the trailing message: everything after the last
    // token that parses as a time belongs to the reminder text.
    let tokens: Vec<&str> = text.split_whitespace().collect();
    if tokens.is_empty() {
        return None;
    }

    for split in (1..=tokens.len().min(3)).rev() {
        let head = tokens[..split].join(" ");
        let rest = tokens[split..].join(" ");
        if let Some(due) = parse_due_head(&head, now) {
            return Some((due, rest));
        }
    }
    None
}

fn parse_due_head(head: &str, now: chrono::DateTime<Local>) -> Option<i64> {
    let lower = head.to_lowercase();

    // Full date and time.
    for format in ["%Y-%m-%d %H:%M", "%Y-%m-%d %H:%M:%S"] {
        if let Ok(value) = NaiveDateTime::parse_from_str(head, format) {
            return Some(Local.from_local_datetime(&value).single()?.timestamp());
        }
    }
    // Time only, today or tomorrow.
    for format in ["%H:%M", "%I:%M%p", "%I%p", "%I:%M %p", "%I %p"] {
        let candidate = if format.contains('p') {
            lower.replace(' ', "")
        } else {
            head.to_string()
        };
        if let Ok(time) = NaiveTime::parse_from_str(&candidate, format) {
            let today = now.date_naive();
            let mut due = Local
                .from_local_datetime(&NaiveDateTime::new(today, time))
                .single()?
                .timestamp();
            if due <= now.timestamp() {
                due += 86_400;
            }
            return Some(due);
        }
    }
    // Month/day with a time is handled by the token split above; month/day
    // alone lands at 09:00.
    for format in ["%b %d", "%B %d", "%d %b", "%d %B"] {
        let with_year = format!("{} {}", head, now.year());
        let with_year = NaiveDate::parse_from_str(&with_year, &format!("{format} %Y"));
        if let Ok(date) = with_year {
            let due = Local
                .from_local_datetime(&NaiveDateTime::new(
                    date,
                    NaiveTime::from_hms_opt(9, 0, 0)?,
                ))
                .single()?
                .timestamp();
            return Some(if due <= now.timestamp() { due + 86_400 } else { due });
        }
    }
    None
}

pub fn human_seconds(seconds: u64) -> String {
    if seconds % 3600 == 0 && seconds >= 3600 {
        format!("{}-hour", seconds / 3600)
    } else if seconds % 60 == 0 && seconds >= 60 {
        format!("{}-minute", seconds / 60)
    } else {
        format!("{seconds}-second")
    }
}

/// "in 10 minutes" reads better than an epoch in a toast.
pub fn describe_due(due: i64) -> String {
    let now = Local::now().timestamp();
    let delta = (due - now).max(0);
    if delta < 90 {
        "in under 2 minutes".into()
    } else if delta < 3600 {
        format!("in {} minutes", (delta + 59) / 60)
    } else if delta < 86_400 {
        format!("at {}", Local.timestamp_opt(due, 0).single().map(|d| d.format("%H:%M").to_string()).unwrap_or_else(|| "soon".into()))
    } else {
        format!(
            "on {}",
            Local
                .timestamp_opt(due, 0)
                .single()
                .map(|d| d.format("%b %d, %H:%M").to_string())
                .unwrap_or_else(|| "a later day".into())
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_durations() {
        assert_eq!(parse_duration("10m").unwrap().seconds, 600);
        assert_eq!(parse_duration("90s").unwrap().seconds, 90);
        assert_eq!(parse_duration("1h30m").unwrap().seconds, 5400);
        assert_eq!(parse_duration("1h 30m").unwrap().seconds, 5400);
        assert!(parse_duration("soon").is_none());
    }

    #[test]
    fn parses_reminder_times() {
        let (due, text) = parse_due("18:00 call mom").expect("time");
        assert!(due > 0);
        assert_eq!(text, "call mom");
    }
}

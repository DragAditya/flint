//! Instant answers: unit and date math run locally, weather / currency / IP
//! call a public API and are cached. Nothing here runs unless the user turns on
//! "Online answers", except the local conversions.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde_json::Value;

#[derive(Debug, Clone)]
pub struct Answer {
    pub title: String,
    pub subtitle: String,
    pub copy: String,
    /// Optional page the answer came from.
    pub url: Option<String>,
}

struct Cached {
    answer: Answer,
    fetched: Instant,
    ttl: Duration,
}

static CACHE: Mutex<Option<HashMap<String, Cached>>> = Mutex::new(None);

/// Suggestions change constantly, so they get a shorter life than answers.
static SUGGESTIONS: Mutex<Option<Vec<(String, Vec<String>, Instant)>>> = Mutex::new(None);
const SUGGESTION_TTL: Duration = Duration::from_secs(120);

fn cache_key(query: &str) -> String {
    query.trim().to_lowercase()
}

fn with_cache<F, R>(action: F) -> R
where
    F: FnOnce(&mut HashMap<String, Cached>) -> R,
{
    let mut guard = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if guard.is_none() {
        *guard = Some(HashMap::new());
    }
    action(guard.as_mut().unwrap())
}

pub fn cached(query: &str) -> Option<Answer> {
    let key = cache_key(query);
    with_cache(|map| {
        let entry = map.get(&key)?;
        if entry.fetched.elapsed() > entry.ttl {
            return None;
        }
        Some(entry.answer.clone())
    })
}

fn store(query: &str, answer: Answer, ttl: Duration) {
    let key = cache_key(query);
    with_cache(|map| {
        map.insert(
            key,
            Cached {
                answer,
                fetched: Instant::now(),
                ttl,
            },
        );
    });
}

// ---------------------------------------------------------------- units

const LENGTH: &[(&str, f64)] = &[
    ("mm", 0.001),
    ("millimeter", 0.001),
    ("millimetre", 0.001),
    ("cm", 0.01),
    ("centimeter", 0.01),
    ("m", 1.0),
    ("meter", 1.0),
    ("metre", 1.0),
    ("km", 1000.0),
    ("kilometer", 1000.0),
    ("in", 0.0254),
    ("inch", 0.0254),
    ("ft", 0.3048),
    ("foot", 0.3048),
    ("feet", 0.3048),
    ("yd", 0.9144),
    ("yard", 0.9144),
    ("mi", 1609.344),
    ("mile", 1609.344),
];

const MASS: &[(&str, f64)] = &[
    ("mg", 0.000001),
    ("g", 0.001),
    ("gram", 0.001),
    ("kg", 1.0),
    ("kilogram", 1.0),
    ("oz", 0.028349523125),
    ("ounce", 0.028349523125),
    ("lb", 0.45359237),
    ("lbs", 0.45359237),
    ("pound", 0.45359237),
    ("st", 6.35029318),
    ("stone", 6.35029318),
    ("t", 1000.0),
    ("tonne", 1000.0),
];

const VOLUME: &[(&str, f64)] = &[
    ("ml", 0.001),
    ("l", 1.0),
    ("liter", 1.0),
    ("litre", 1.0),
    ("cup", 0.2365882365),
    ("pint", 0.473176473),
    ("quart", 0.946352946),
    ("gal", 3.785411784),
    ("gallon", 3.785411784),
    ("tbsp", 0.0147867648),
    ("tsp", 0.00492892159),
];

const DATA: &[(&str, f64)] = &[
    ("b", 1.0),
    ("byte", 1.0),
    ("kb", 1024.0),
    ("kilobyte", 1024.0),
    ("mb", 1_048_576.0),
    ("megabyte", 1_048_576.0),
    ("gb", 1_073_741_824.0),
    ("gigabyte", 1_073_741_824.0),
    ("tb", 1_099_511_627_776.0),
    ("terabyte", 1_099_511_627_776.0),
];

const TIME: &[(&str, f64)] = &[
    ("sec", 1.0),
    ("second", 1.0),
    ("min", 60.0),
    ("minute", 60.0),
    ("hour", 3600.0),
    ("hr", 3600.0),
    ("day", 86_400.0),
    ("week", 604_800.0),
];

const SPEED: &[(&str, f64)] = &[
    ("kmh", 1.0),
    ("km/h", 1.0),
    ("mph", 1.609_344),
    ("m/s", 3.6),
    ("knot", 1.852),
];

fn find_unit(table: &[(&str, f64)], unit: &str) -> Option<f64> {
    if let Some((_, factor)) = table.iter().find(|(name, _)| *name == unit) {
        return Some(*factor);
    }
    // People type plurals: "10 km to miles", "2 pounds in kg".
    if let Some(singular) = unit.strip_suffix("es") {
        if let Some((_, factor)) = table.iter().find(|(name, _)| *name == singular) {
            return Some(*factor);
        }
    }
    let singular = unit.strip_suffix('s')?;
    table
        .iter()
        .find(|(name, _)| *name == singular)
        .map(|(_, factor)| *factor)
}

fn format_number(value: f64) -> String {
    if (value - value.round()).abs() < 1e-9 && value.abs() < 1e15 {
        return format!("{}", value.round() as i64);
    }
    let mut text = format!("{value:.4}");
    while text.ends_with('0') {
        text.pop();
    }
    if text.ends_with('.') {
        text.pop();
    }
    text
}

fn convert(text: &str) -> Option<Answer> {
    let lower = text.trim().to_lowercase().replace('°', "");
    let lower = lower.replace(" in ", " to ");
    let (left, right) = lower.split_once(" to ")?;
    let right_unit = right.trim();

    let mut parts = left.split_whitespace();
    let amount: f64 = parts.next()?.replace(',', "").parse().ok()?;
    let from_unit = parts.next()?.to_string();

    // Temperature needs offsets, not just a factor.
    let temperature = match (from_unit.as_str(), right_unit) {
        ("c", "f") | ("celsius", "fahrenheit") => Some(amount * 9.0 / 5.0 + 32.0),
        ("f", "c") | ("fahrenheit", "celsius") => Some((amount - 32.0) * 5.0 / 9.0),
        ("c", "k") | ("celsius", "kelvin") => Some(amount + 273.15),
        ("k", "c") | ("kelvin", "celsius") => Some(amount - 273.15),
        _ => None,
    };
    if let Some(value) = temperature {
        return Some(Answer {
            title: format!("{} {right_unit}", format_number(value)),
            subtitle: format!("{text} · converted"),
            copy: format_number(value),
            url: None,
        });
    }

    for table in [LENGTH, MASS, VOLUME, DATA, TIME, SPEED] {
        let (Some(from), Some(to)) = (
            find_unit(table, from_unit.as_str()),
            find_unit(table, right_unit),
        ) else {
            continue;
        };
        let value = amount * from / to;
        return Some(Answer {
            title: format!("{} {right_unit}", format_number(value)),
            subtitle: format!("{text} · converted"),
            copy: format_number(value),
            url: None,
        });
    }
    None
}

// ---------------------------------------------------------------- dates

fn parse_target_date(value: &str) -> Option<chrono::NaiveDate> {
    use chrono::{Datelike, NaiveDate};

    if let Ok(date) = NaiveDate::parse_from_str(value, "%Y-%m-%d") {
        return Some(date);
    }
    let today = chrono::Local::now().date_naive();
    for format in ["%b %d %Y", "%B %d %Y", "%d %b %Y", "%d %B %Y"] {
        let with_year = format!("{} {value}", today.year());
        if format.starts_with("%b") || format.starts_with("%B") {
            if let Ok(date) = NaiveDate::parse_from_str(&format!("{value} {}", today.year()), format) {
                return Some(date);
            }
        }
        if let Ok(date) = NaiveDate::parse_from_str(&with_year, format) {
            return Some(date);
        }
    }
    // "dec 25" style: month name then day.
    let parts: Vec<&str> = value.split_whitespace().collect();
    if parts.len() == 2 {
        for pattern in ["%b %d", "%B %d", "%d %b", "%d %B"] {
            if let Ok(parsed) = NaiveDate::parse_from_str(
                &format!("{} {}", parts[0], parts[1]),
                &format!("{pattern} %Y"),
            ) {
                return Some(parsed);
            }
        }
    }
    None
}

fn date_answer(text: &str) -> Option<Answer> {
    use chrono::Datelike;

    let lower = text.trim().to_lowercase();
    let rest = lower
        .strip_prefix("days until ")
        .or_else(|| lower.strip_prefix("days till "))
        .or_else(|| lower.strip_prefix("how many days until "))
        .or_else(|| lower.strip_prefix("days to "))?;
    let date = parse_target_date(rest.trim())?;
    let today = chrono::Local::now().date_naive();
    let mut target = date;
    if target < today {
        target = chrono::NaiveDate::from_ymd_opt(target.year() + 1, target.month(), target.day())?;
    }
    let days = (target - today).num_days();
    Some(Answer {
        title: format!("{days} day{}", if days == 1 { "" } else { "s" }),
        subtitle: format!("until {} {}", target.format("%b %d"), target.year()),
        copy: days.to_string(),
        url: None,
    })
}

// ---------------------------------------------------------------- online

fn strip_html(value: &str) -> String {
    value
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
}

fn http_get(url: &str) -> Option<String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(8)))
        .user_agent("Flint/0.1")
        .build()
        .into();
    let mut response = agent.get(url).call().ok()?;
    response.body_mut().read_to_string().ok()
}

pub fn needs_online(text: &str) -> Option<&'static str> {
    let lower = text.trim().to_lowercase();
    if lower == "ip" || lower == "my ip" || lower == "what is my ip" {
        return Some("ip");
    }
    if lower.starts_with("weather ") || lower.starts_with("forecast ") {
        return Some("weather");
    }
    if lower.starts_with("tr ") || lower.starts_with("translate ") {
        return Some("translate");
    }
    // "<amount> <currency> to <currency>" where both are 3 letters.
    let words: Vec<&str> = lower.split_whitespace().collect();
    if words.len() == 4 && words[2] == "to" || words.len() == 4 && words[2] == "in" {
        let amount = words[0].replace(',', "");
        if amount.parse::<f64>().is_ok()
            && words[1].len() == 3
            && words[3].len() == 3
            && !is_local_unit(words[1])
            && !is_local_unit(words[3])
        {
            return Some("currency");
        }
    }
    None
}

fn is_local_unit(word: &str) -> bool {
    [LENGTH, MASS, VOLUME, DATA, TIME, SPEED]
        .iter()
        .any(|table| find_unit(table, word).is_some())
}

pub fn fetch(text: &str, kind: &str) -> Option<Answer> {
    match kind {
        "ip" => {
            let body = http_get("https://api.ipify.org?format=json")?;
            let value: Value = serde_json::from_str(&body).ok()?;
            let ip = value.get("ip")?.as_str()?.to_string();
            Some(Answer {
                title: ip.clone(),
                subtitle: "Public IP address".into(),
                copy: ip,
                url: Some("https://ifconfig.me".into()),
            })
        }
        "weather" => {
            let city = text
                .trim()
                .split_once(' ')
                .map(|(_, rest)| rest.trim())
                .unwrap_or("");
            if city.is_empty() {
                return None;
            }
            let geo_url = format!(
                "https://geocoding-api.open-meteo.com/v1/search?name={}&count=1&language=en&format=json",
                urlencode(city)
            );
            let geo: Value = serde_json::from_str(&http_get(&geo_url)?).ok()?;
            let first = geo.get("results")?.get(0)?;
            let name = first.get("name")?.as_str()?.to_string();
            let country = first
                .get("country_code")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let lat = first.get("latitude")?.as_f64()?;
            let lon = first.get("longitude")?.as_f64()?;

            let forecast_url = format!(
                "https://api.open-meteo.com/v1/forecast?latitude={lat}&longitude={lon}&current=temperature_2m,apparent_temperature,weather_code,wind_speed_10m"
            );
            let body: Value = serde_json::from_str(&http_get(&forecast_url)?).ok()?;
            let current = body.get("current")?;
            let temp = current.get("temperature_2m")?.as_f64()?;
            let feels = current
                .get("apparent_temperature")
                .and_then(|v| v.as_f64())
                .unwrap_or(temp);
            let code = current
                .get("weather_code")
                .and_then(|v| v.as_i64())
                .unwrap_or(0);
            let wind = current
                .get("wind_speed_10m")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0);
            let summary = weather_text(code);
            Some(Answer {
                title: format!("{:.0}°C · {summary}", temp),
                subtitle: format!(
                    "{name}{} · feels like {feels:.0}°C · wind {wind:.0} km/h",
                    if country.is_empty() {
                        String::new()
                    } else {
                        format!(", {country}")
                    }
                ),
                copy: format!("{name}: {temp:.0}°C, {summary}"),
                url: Some(format!("https://wttr.in/{city}")),
            })
        }
        "currency" => {
            let lower = text.trim().to_lowercase();
            let words: Vec<&str> = lower.split_whitespace().collect();
            let amount = words.first()?.replace(',', "").parse::<f64>().ok()?;
            let from = words.get(1)?.to_uppercase();
            let to = words.get(3)?.to_uppercase();
            let url = format!(
                "https://api.frankfurter.app/latest?amount={amount}&from={from}&to={to}"
            );
            let body: Value = serde_json::from_str(&http_get(&url)?).ok()?;
            let value = body.get("rates")?.get(&to)?.as_f64()?;
            Some(Answer {
                title: format!("{} {to}", format_number(value)),
                subtitle: format!("{amount} {from} · European Central Bank rates"),
                copy: format_number(value),
                url: Some("https://www.frankfurter.app/".into()),
            })
        }
        "translate" => {
            let source = text
                .trim()
                .split_once(' ')
                .map(|(_, rest)| rest.trim())
                .unwrap_or("");
            if source.is_empty() {
                return None;
            }
            let url = format!(
                "https://translate.googleapis.com/translate_a/single?client=gtx&sl=auto&tl=en&dt=t&q={}",
                urlencode(source)
            );
            let body = http_get(&url)?;
            let parsed: Value = serde_json::from_str(&body).ok()?;
            let segments = parsed.get(0)?.as_array()?;
            let mut out = String::new();
            for segment in segments {
                if let Some(part) = segment.get(0).and_then(|v| v.as_str()) {
                    out.push_str(part);
                }
            }
            let translated = strip_html(out.trim());
            if translated.is_empty() {
                return None;
            }
            Some(Answer {
                title: translated.clone(),
                subtitle: format!("Translated “{source}” to English"),
                copy: translated,
                url: Some(format!(
                    "https://translate.google.com/?sl=auto&tl=en&text={}",
                    urlencode(source)
                )),
            })
        }
        _ => None,
    }
}

fn urlencode(value: &str) -> String {
    let mut out = String::new();
    for byte in value.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*byte as char)
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

fn weather_text(code: i64) -> &'static str {
    match code {
        0 => "Clear",
        1 | 2 => "Partly cloudy",
        3 => "Overcast",
        45 | 48 => "Fog",
        51 | 53 | 55 | 56 | 57 => "Drizzle",
        61 | 63 | 65 | 66 | 67 => "Rain",
        71 | 73 | 75 | 77 => "Snow",
        80 | 81 | 82 => "Showers",
        85 | 86 => "Snow showers",
        95 | 96 | 99 => "Thunderstorm",
        _ => "Cloudy",
    }
}

/// Everything that does not need the network.
pub fn local(text: &str) -> Option<Answer> {
    date_answer(text).or_else(|| convert(text))
}

pub fn cached_suggestions(query: &str) -> Option<Vec<String>> {
    let key = query.trim().to_lowercase();
    let mut guard = SUGGESTIONS.lock().unwrap_or_else(|e| e.into_inner());
    let list = guard.get_or_insert_with(Vec::new);
    list.retain(|(_, _, at)| at.elapsed() < SUGGESTION_TTL);
    list.iter()
        .find(|(cached, _, _)| *cached == key)
        .map(|(_, items, _)| items.clone())
}

pub fn store_suggestions(query: &str, items: Vec<String>) {
    let key = query.trim().to_lowercase();
    let mut guard = SUGGESTIONS.lock().unwrap_or_else(|e| e.into_inner());
    let list = guard.get_or_insert_with(Vec::new);
    list.retain(|(cached, _, _)| *cached != key);
    list.push((key, items, Instant::now()));
    if list.len() > 40 {
        list.remove(0);
    }
}

/// Google's suggest endpoint answers with a JSON array of suggestions.
pub fn fetch_suggestions(query: &str) -> Option<Vec<String>> {
    let url = format!(
        "https://suggestqueries.google.com/complete/search?client=firefox&q={}",
        urlencode(query)
    );
    let body = http_get(&url)?;
    let parsed: Value = serde_json::from_str(&body).ok()?;
    let items = parsed.get(1)?.as_array()?;
    let mut out = Vec::new();
    for item in items {
        let value = item.get(0)?.as_str()?.trim().to_string();
        if !value.is_empty() && !out.iter().any(|existing: &String| existing.eq_ignore_ascii_case(&value))
        {
            out.push(value);
        }
    }
    Some(out)
}

pub fn store_answer(query: &str, answer: Answer, ttl_secs: u64) {
    store(query, answer, Duration::from_secs(ttl_secs));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_units() {
        let km = convert("10 km to miles").expect("length");
        assert_eq!(km.title, "6.2137 miles");
        let gb = convert("2 gb in mb").expect("data");
        assert_eq!(gb.title, "2048 mb");
        let temp = convert("100 c to f").expect("temperature");
        assert_eq!(temp.title, "212 f");
    }

    #[test]
    fn counts_days() {
        let answer = date_answer("days until 2027-01-01").expect("date");
        assert!(answer.title.contains("day"));
    }

    #[test]
    fn leaves_unknown_text_alone() {
        assert!(local("chrome").is_none());
        assert!(local("make it faster").is_none());
    }
}

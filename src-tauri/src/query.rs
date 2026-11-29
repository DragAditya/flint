use chrono::{Datelike, Duration, Local, TimeZone};
use url::Url;

use crate::settings::{Alias, Settings};

#[derive(Debug, Clone, Default)]
pub struct SizeFilter {
    pub min: Option<u64>,
    pub max: Option<u64>,
}

#[derive(Debug, Clone, Default)]
pub struct DateFilter {
    pub after: Option<i64>,
    pub before: Option<i64>,
}

#[derive(Debug, Clone, Default)]
pub struct ParsedQuery {
    pub text: String,
    pub ext: Vec<String>,
    pub kinds: Vec<String>,
    pub size: Option<SizeFilter>,
    pub modified: Option<DateFilter>,
    pub created: Option<DateFilter>,
    pub name: Option<String>,
    pub path: Option<String>,
    pub content: Option<String>,
    pub errors: Vec<String>,
    pub file_only: bool,
    /// Explicit provider scope, from `in:` or `only:`.
    pub only: Vec<String>,
    /// Search engine chosen with `engine:`.
    pub engine: Option<String>,
    /// Domain restriction from `site:`.
    pub site: Option<String>,
    /// The query asked for web results only, so local candidates are skipped.
    pub web_only: bool,
}

pub fn parse(raw: &str) -> ParsedQuery {
    let mut parsed = ParsedQuery {
        ..Default::default()
    };

    let raw = match raw.trim_start().strip_prefix('?') {
        Some(rest) => {
            parsed.web_only = true;
            rest
        }
        None => raw,
    };

    let tokens = tokenize(raw, &mut parsed.errors);
    let mut text_parts = Vec::new();

    for token in tokens {
        let Some(colon) = token.find(':') else {
            text_parts.push(token);
            continue;
        };

        let key = token[..colon].to_lowercase();
        let value = token[colon + 1..].trim().to_string();

        match key.as_str() {
            "ext" => {
                let extensions: Vec<String> = value
                    .split([',', ';'])
                    .map(|part| part.trim().trim_start_matches('.').to_lowercase())
                    .filter(|part| !part.is_empty())
                    .collect();
                if extensions.is_empty() {
                    parsed.errors.push("ext: needs an extension, for example ext:pdf".into());
                } else {
                    parsed.ext.extend(extensions);
                    parsed.file_only = true;
                }
            }
            "type" => {
                let kinds = parse_type(&value);
                if kinds.is_empty() {
                    parsed.errors.push(format!(
                        "Unknown type '{value}'. Try image, video, audio, document, archive, code, or folder."
                    ));
                } else {
                    for kind in kinds {
                        if kind == "folder" {
                            parsed.kinds.push("folder".into());
                        } else {
                            parsed.ext.push(kind);
                        }
                    }
                    parsed.file_only = true;
                }
            }
            "size" => match parse_size(&value) {
                Ok(filter) => {
                    parsed.size = Some(filter);
                    parsed.file_only = true;
                }
                Err(error) => parsed.errors.push(error),
            },
            "modified" => match parse_date(&value) {
                Ok(filter) => {
                    parsed.modified = Some(filter);
                    parsed.file_only = true;
                }
                Err(error) => parsed.errors.push(error),
            },
            "created" => match parse_date(&value) {
                Ok(filter) => {
                    parsed.created = Some(filter);
                    parsed.file_only = true;
                }
                Err(error) => parsed.errors.push(error),
            },
            "name" => {
                if value.is_empty() {
                    parsed.errors.push("name: needs a value".into());
                } else {
                    parsed.name = Some(value);
                    parsed.file_only = true;
                }
            }
            "path" => {
                if value.is_empty() {
                    parsed.errors.push("path: needs a value".into());
                } else {
                    parsed.path = Some(value);
                    parsed.file_only = true;
                }
            }
            "in" | "only" | "scope" => {
                if value.is_empty() {
                    parsed.errors.push(format!("{key}: needs a scope, for example {key}:web or {key}:apps"));
                } else {
                    let scopes = parse_scopes(&value);
                    if scopes.is_empty() {
                        parsed.errors.push(format!(
                            "Unknown scope '{value}'. Try web, apps, files, folders, commands, browser, or history."
                        ));
                    } else {
                        for scope in scopes {
                            if scope == "web" {
                                parsed.web_only = true;
                            }
                            if scope == "files" || scope == "folders" {
                                parsed.file_only = true;
                            }
                            parsed.only.push(scope);
                        }
                    }
                }
            }
            "engine" | "via" => {
                if value.is_empty() {
                    parsed.errors.push(format!("{key}: needs an alias, for example {key}:yt"));
                } else {
                    parsed.engine = Some(value);
                }
            }
            "site" => {
                let domain = value
                    .trim()
                    .trim_start_matches("https://")
                    .trim_start_matches("http://")
                    .trim_end_matches('/')
                    .to_lowercase();
                if domain.is_empty() || !domain.contains('.') {
                    parsed.errors.push("site: needs a domain, for example site:github.com".into());
                } else {
                    parsed.site = Some(domain);
                    parsed.web_only = true;
                }
            }
            "content" => {
                if value.is_empty() {
                    parsed.errors.push("content: needs a value".into());
                } else {
                    parsed.content = Some(value);
                    parsed.errors.push(
                        "Content search is planned for Phase 4. Use name: or ext: for now.".into(),
                    );
                    parsed.file_only = true;
                }
            }
            _ => {
                // Not a known operator: keep the token as normal search text.
                text_parts.push(token);
            }
        }
    }

    parsed.text = text_parts.join(" ").trim().to_string();
    parsed
}

fn tokenize(input: &str, errors: &mut Vec<String>) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;

    for c in input.chars() {
        match quote {
            Some(q) => {
                if c == q {
                    quote = None;
                } else {
                    current.push(c);
                }
            }
            None => {
                if c == '"' || c == '\'' {
                    quote = Some(c);
                } else if c.is_whitespace() {
                    if !current.is_empty() {
                        tokens.push(std::mem::take(&mut current));
                    }
                } else {
                    current.push(c);
                }
            }
        }
    }

    if quote.is_some() {
        errors.push("A quote is still open. Close it to finish the search.".into());
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}

fn parse_scopes(value: &str) -> Vec<String> {
    value
        .split([',', ';'])
        .map(|part| part.trim().to_lowercase())
        .filter_map(|part| match part.as_str() {
            "web" | "browser" | "internet" => Some("web".to_string()),
            "app" | "apps" | "application" => Some("apps".to_string()),
            "file" | "files" => Some("files".to_string()),
            "folder" | "folders" => Some("folders".to_string()),
            "command" | "commands" | "cmd" => Some("commands".to_string()),
            "history" | "browserhistory" => Some("history".to_string()),
            _ => None,
        })
        .collect()
}

fn parse_type(value: &str) -> Vec<String> {
    let extensions: &[&str] = match value.to_lowercase().as_str() {
        "image" => &["jpg", "jpeg", "png", "gif", "webp", "bmp", "svg", "ico", "tiff", "tif"],
        "video" => &["mp4", "mkv", "avi", "mov", "wmv", "webm", "m4v", "flv"],
        "audio" => &["mp3", "wav", "flac", "m4a", "ogg", "aac", "wma"],
        "document" | "doc" => &[
            "pdf", "doc", "docx", "txt", "md", "rtf", "xls", "xlsx", "ppt", "pptx", "csv",
        ],
        "archive" => &["zip", "rar", "7z", "tar", "gz", "bz2", "xz"],
        "code" => &[
            "rs", "ts", "tsx", "js", "jsx", "py", "java", "c", "cc", "cpp", "h", "hpp", "go",
            "json", "toml", "yaml", "yml", "html", "css", "scss", "sh", "ps1", "sql",
        ],
        "folder" => &["__folder__"],
        _ => &[],
    };

    if extensions == ["__folder__"] {
        return vec!["folder".into()];
    }
    extensions.iter().map(|ext| ext.to_string()).collect()
}

fn parse_size(value: &str) -> Result<SizeFilter, String> {
    let value = value.trim().to_lowercase();
    if value.is_empty() {
        return Err("size: needs a value, for example size:>100mb".into());
    }

    if let Some((left, right)) = value.split_once("..") {
        let min = parse_size_value(left)?;
        let max = parse_size_value(right)?;
        if min > max {
            return Err("size: the minimum is larger than the maximum".into());
        }
        return Ok(SizeFilter {
            min: Some(min),
            max: Some(max),
        });
    }

    if let Some(rest) = value.strip_prefix(">=") {
        return Ok(SizeFilter {
            min: Some(parse_size_value(rest)?),
            max: None,
        });
    }
    if let Some(rest) = value.strip_prefix("<=") {
        return Ok(SizeFilter {
            min: None,
            max: Some(parse_size_value(rest)?),
        });
    }
    if let Some(rest) = value.strip_prefix('>') {
        return Ok(SizeFilter {
            min: Some(parse_size_value(rest)? + 1),
            max: None,
        });
    }
    if let Some(rest) = value.strip_prefix('<') {
        return Ok(SizeFilter {
            min: None,
            max: Some(parse_size_value(rest)?.saturating_sub(1)),
        });
    }

    Ok(SizeFilter {
        min: Some(parse_size_value(&value)?),
        max: None,
    })
}

fn parse_size_value(value: &str) -> Result<u64, String> {
    let value = value.trim();
    if value.is_empty() {
        return Err("size: missing a number".into());
    }

    let split = value
        .find(|c: char| !c.is_ascii_digit() && c != '.' && c != ' ')
        .unwrap_or(value.len());
    let number = value[..split].trim().replace(' ', "");
    let unit = value[split..].trim();

    let number: f64 = number
        .parse()
        .map_err(|_| format!("size: '{value}' is not a number"))?;

    let multiplier = match unit {
        "" | "b" | "byte" | "bytes" => 1.0,
        "kb" | "k" | "kib" => 1024.0,
        "mb" | "m" | "mib" => 1024.0 * 1024.0,
        "gb" | "g" | "gib" => 1024.0 * 1024.0 * 1024.0,
        "tb" | "t" | "tib" => 1024.0 * 1024.0 * 1024.0 * 1024.0,
        _ => return Err(format!("size: unknown unit '{unit}'")),
    };

    Ok((number * multiplier) as u64)
}

fn parse_date(value: &str) -> Result<DateFilter, String> {
    let value = value.trim().to_lowercase();
    let now = Local::now();

    match value.as_str() {
        "today" => {
            let start = start_of_day(now.date_naive())?;
            return Ok(DateFilter {
                after: Some(start),
                before: Some(start + 86_400),
            });
        }
        "yesterday" => {
            let start = start_of_day((now - Duration::days(1)).date_naive())?;
            return Ok(DateFilter {
                after: Some(start),
                before: Some(start + 86_400),
            });
        }
        "last-week" | "last week" => {
            return Ok(DateFilter {
                after: Some((now - Duration::days(7)).timestamp()),
                before: None,
            });
        }
        "last-month" | "last month" => {
            return Ok(DateFilter {
                after: Some((now - Duration::days(30)).timestamp()),
                before: None,
            });
        }
        "" => return Err("modified: needs a value, for example modified:today".into()),
        _ => {}
    }

    if let Some((left, right)) = value.split_once("..") {
        let after = parse_iso_date(left)?;
        let before = parse_iso_date(right)? + 86_400;
        if after > before {
            return Err("modified: the start date is after the end date".into());
        }
        return Ok(DateFilter {
            after: Some(after),
            before: Some(before),
        });
    }

    let start = parse_iso_date(&value)?;
    Ok(DateFilter {
        after: Some(start),
        before: Some(start + 86_400),
    })
}

fn parse_iso_date(value: &str) -> Result<i64, String> {
    let date = chrono::NaiveDate::parse_from_str(value.trim(), "%Y-%m-%d")
        .map_err(|_| format!("modified: '{value}' is not a date. Use today, yesterday, last-week, last-month, or YYYY-MM-DD."))?;
    start_of_day(date)
}

fn start_of_day(date: chrono::NaiveDate) -> Result<i64, String> {
    Local
        .with_ymd_and_hms(date.year(), date.month(), date.day(), 0, 0, 0)
        .single()
        .map(|dt| dt.timestamp())
        .ok_or_else(|| "Could not resolve that date".to_string())
}

pub fn evaluate(query: &str) -> Option<String> {
    let query = query.trim();
    if query.is_empty() {
        return None;
    }

    if let Some(result) = percent_of(query) {
        return Some(format_number(result));
    }

    let has_operator = query
        .chars()
        .any(|c| matches!(c, '+' | '-' | '*' | '/' | '^' | '%' | '(' | ')'));
    let has_function = ["sqrt", "abs", "sin", "cos", "tan", "log", "ln", "exp"]
        .iter()
        .any(|name| query.to_lowercase().starts_with(name));

    if !has_operator && !has_function {
        return None;
    }

    let value = meval::eval_str(query).ok()?;
    if !value.is_finite() {
        return None;
    }
    Some(format_number(value))
}

fn percent_of(query: &str) -> Option<f64> {
    let lower = query.to_lowercase();
    let (left, right) = lower.split_once(" of ")?;
    let left = left.trim().strip_suffix('%')?.trim();
    let percent: f64 = left.parse().ok()?;
    let total: f64 = right.trim().parse().ok()?;
    Some(percent / 100.0 * total)
}

fn format_number(value: f64) -> String {
    if value.fract() == 0.0 && value.abs() < 9_000_000_000_000_000.0 {
        return format!("{}", value as i64);
    }
    let mut text = format!("{value:.8}");
    while text.ends_with('0') {
        text.pop();
    }
    if text.ends_with('.') {
        text.pop();
    }
    text
}

pub fn detect_url(query: &str) -> Option<String> {
    let query = query.trim();
    if query.is_empty() || query.contains(' ') {
        return None;
    }

    if let Ok(url) = Url::parse(query) {
        if matches!(url.scheme(), "http" | "https" | "file" | "mailto") {
            return Some(url.to_string());
        }
    }

    let lower = query.to_lowercase();
    if lower.starts_with("localhost:") || lower.starts_with("127.0.0.1") || lower.starts_with("[::1]") {
        return Some(format!("http://{query}"));
    }

    if !query.contains('.') {
        return None;
    }

    let host = query
        .split(['/', '?', '#'])
        .next()
        .unwrap_or(query)
        .split(':')
        .next()
        .unwrap_or(query);
    let tld = host.rsplit('.').next().unwrap_or("");
    if tld.len() < 2 || !tld.chars().all(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    if is_file_extension(tld) {
        return None;
    }

    Some(format!("https://{query}"))
}

fn is_file_extension(value: &str) -> bool {
    matches!(
        value,
        "pdf"
            | "doc"
            | "docx"
            | "txt"
            | "md"
            | "rtf"
            | "xls"
            | "xlsx"
            | "ppt"
            | "pptx"
            | "csv"
            | "jpg"
            | "jpeg"
            | "png"
            | "gif"
            | "webp"
            | "bmp"
            | "svg"
            | "mp4"
            | "mkv"
            | "avi"
            | "mov"
            | "mp3"
            | "wav"
            | "flac"
            | "zip"
            | "rar"
            | "7z"
            | "exe"
            | "msi"
            | "lnk"
            | "rs"
            | "ts"
            | "tsx"
            | "js"
            | "jsx"
            | "py"
            | "java"
            | "c"
            | "cpp"
            | "h"
            | "go"
            | "json"
            | "toml"
            | "yaml"
            | "yml"
            | "html"
            | "css"
    )
}

/// One alias hit for a query: the engine, the remaining text, and the URL.
#[derive(Debug, Clone)]
pub struct AliasMatch {
    pub alias: Alias,
    pub text: String,
    pub url: String,
    /// True when the user typed an explicit `!keyword`.
    pub explicit: bool,
}

pub fn alias_url(alias: &Alias, text: &str) -> String {
    let encoded: String = url::form_urlencoded::byte_serialize(text.as_bytes()).collect();
    if alias.url_template.contains("{query}") {
        alias.url_template.replace("{query}", &encoded)
    } else if alias.url_template.contains("%s") {
        alias.url_template.replace("%s", &encoded)
    } else {
        format!("{}{}", alias.url_template, encoded)
    }
}

pub fn alias_host(alias: &Alias) -> Option<String> {
    let probe = alias
        .url_template
        .replace("{query}", "x")
        .replace("%s", "x");
    Url::parse(&probe)
        .ok()
        .and_then(|url| url.host_str().map(|host| host.trim_start_matches("www.").to_string()))
}

/// The site root for a bare keyword, so typing `github` opens GitHub.
pub fn alias_root(alias: &Alias) -> Option<String> {
    let probe = alias
        .url_template
        .replace("{query}", "")
        .replace("%s", "");
    let url = Url::parse(&probe).ok()?;
    let host = url.host_str()?;
    Some(format!("{}://{}/", url.scheme(), host))
}

fn find_alias<'a>(aliases: &'a [Alias], token: &str) -> Option<&'a Alias> {
    let token = token.trim().trim_start_matches('!').to_lowercase();
    if token.is_empty() {
        return None;
    }
    aliases.iter().find(|alias| {
        alias.enabled
            && (alias.keyword.to_lowercase() == token
                || alias.name.to_lowercase() == token
                || alias.name.to_lowercase().replace(' ', "") == token)
    })
}

fn find_by_keyword<'a>(aliases: &'a [Alias], token: &str) -> Option<&'a Alias> {
    let token = token.trim().trim_start_matches('!').to_lowercase();
    aliases
        .iter()
        .find(|alias| alias.enabled && alias.keyword.to_lowercase() == token)
}

/// The alias an `engine:` or `site:` value points at, if any.
pub fn find_engine(settings: &Settings, value: &str) -> Option<Alias> {
    let value = value.trim();
    if let Some(alias) = find_alias(&settings.aliases, value) {
        return Some(alias.clone());
    }
    let domain = value
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_end_matches('/')
        .to_lowercase();
    settings
        .aliases
        .iter()
        .find(|alias| {
            alias.enabled
                && alias_host(alias)
                    .map(|host| host == domain || host.ends_with(&format!(".{domain}")))
                    .unwrap_or(false)
        })
        .cloned()
}

pub fn resolve_alias(query: &str, settings: &Settings) -> Option<AliasMatch> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return None;
    }
    let tokens: Vec<&str> = trimmed.split_whitespace().collect();

    let build = |alias: &Alias, text: &str, explicit: bool| {
        let text = text.trim();
        if text.is_empty() {
            return None;
        }
        Some(AliasMatch {
            alias: alias.clone(),
            text: text.to_string(),
            url: alias_url(alias, text),
            explicit,
        })
    };

    // A leading `!bang`, the classic launcher form.
    if let Some(first) = tokens.first().and_then(|token| token.strip_prefix('!')) {
        if let Some(alias) = find_alias(&settings.aliases, first) {
            let text = tokens[1..].join(" ");
            return build(alias, &text, true);
        }
    }

    // A `!bang` in the middle, so "rust book !gh" still searches GitHub.
    for (index, token) in tokens.iter().enumerate() {
        let Some(keyword) = token.strip_prefix('!') else {
            continue;
        };
        if let Some(alias) = find_alias(&settings.aliases, keyword) {
            let text = tokens
                .iter()
                .enumerate()
                .filter(|(position, _)| *position != index)
                .map(|(_, token)| *token)
                .collect::<Vec<_>>()
                .join(" ");
            return build(alias, &text, true);
        }
    }

    // "yt lofi": a keyword in front of the text.
    if tokens.len() > 1 {
        if let Some(alias) = find_by_keyword(&settings.aliases, tokens[0]) {
            let text = tokens[1..].join(" ");
            return build(alias, &text, true);
        }
    }

    // "google maps berlin": multi-word site names are matched before single-word
    // names, so this is not read as a plain Google search for "maps berlin".
    let lower = trimmed.to_lowercase();
    for alias in settings.aliases.iter().filter(|alias| alias.enabled) {
        let name = alias.name.to_lowercase();
        if name.contains(' ') && lower.starts_with(&format!("{name} ")) {
            let rest = &trimmed[name.len() + 1..];
            return build(alias, rest, true);
        }
    }

    // "youtube lofi": the site's full name in front of the text.
    if tokens.len() > 1 {
        if let Some(alias) = find_alias(&settings.aliases, tokens[0]) {
            let text = tokens[1..].join(" ");
            return build(alias, &text, true);
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_operators() {
        let parsed = parse("ext:pdf modified:today report");
        assert_eq!(parsed.text, "report");
        assert_eq!(parsed.ext, vec!["pdf"]);
        assert!(parsed.modified.is_some());
        assert!(parsed.errors.is_empty());
    }

    #[test]
    fn parses_quoted_values() {
        let parsed = parse("content:\"artificial intelligence\"");
        assert_eq!(parsed.content.as_deref(), Some("artificial intelligence"));
        assert!(parsed.errors.iter().any(|e| e.contains("Phase 4")));
    }

    #[test]
    fn rejects_bad_size() {
        let parsed = parse("size:>huge");
        assert!(!parsed.errors.is_empty());
    }

    #[test]
    fn evaluates_math() {
        assert_eq!(evaluate("500*25").as_deref(), Some("12500"));
        assert_eq!(evaluate("sqrt(144)").as_deref(), Some("12"));
        assert_eq!(evaluate("2^10").as_deref(), Some("1024"));
        assert_eq!(evaluate("(500+250)*3").as_deref(), Some("2250"));
        assert_eq!(evaluate("15% of 2000").as_deref(), Some("300"));
        assert!(evaluate("chrome").is_none());
    }

    #[test]
    fn resolves_aliases_by_keyword_bang_and_name() {
        let settings = Settings::default();

        let bare = resolve_alias("yt lofi beats", &settings).expect("keyword");
        assert_eq!(bare.alias.name, "YouTube");
        assert_eq!(bare.text, "lofi beats");
        assert!(bare.url.contains("lofi+beats"), "{}", bare.url);

        let bang = resolve_alias("!gh rust book", &settings).expect("bang");
        assert_eq!(bang.alias.name, "GitHub");
        assert_eq!(bang.text, "rust book");
        assert!(bang.explicit);

        let inline = resolve_alias("rust book !gh", &settings).expect("inline bang");
        assert_eq!(inline.text, "rust book");

        let named = resolve_alias("google maps berlin", &settings).expect("site name");
        assert_eq!(named.alias.name, "Google Maps");
        assert_eq!(named.text, "berlin");

        assert!(resolve_alias("chrome", &settings).is_none());
    }

    #[test]
    fn alias_root_opens_the_site() {
        let settings = Settings::default();
        let youtube = find_engine(&settings, "youtube").expect("alias");
        assert_eq!(alias_root(&youtube).as_deref(), Some("https://www.youtube.com/"));
    }

    #[test]
    fn parses_web_scopes_and_site() {
        let scope = parse("in:files ext:pdf invoice");
        assert!(scope.file_only);
        assert_eq!(scope.only, vec!["files"]);

        let web = parse("?rust ownership");
        assert!(web.web_only);
        assert_eq!(web.text, "rust ownership");

        let site = parse("site:github.com tauri");
        assert_eq!(site.site.as_deref(), Some("github.com"));
        assert!(site.web_only);
        assert_eq!(site.text, "tauri");

        let engine = parse("engine:yt lofi");
        assert_eq!(engine.engine.as_deref(), Some("yt"));
    }

    #[test]
    fn detects_urls() {
        assert_eq!(
            detect_url("github.com/DragAditya").as_deref(),
            Some("https://github.com/DragAditya")
        );
        assert_eq!(
            detect_url("localhost:3000").as_deref(),
            Some("http://localhost:3000")
        );
        assert!(detect_url("resume.pdf").is_none());
        assert!(detect_url("hello world").is_none());
    }
}

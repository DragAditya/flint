use unicode_normalization::char::is_combining_mark;
use unicode_normalization::UnicodeNormalization;

#[derive(Debug, Clone, Copy)]
pub struct MatchScore {
    pub score: i32,
    pub reason: &'static str,
}

pub fn normalize(input: &str) -> String {
    let lowered: String = input
        .nfkd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(|c| c.to_lowercase())
        .collect();

    let mut out = String::with_capacity(lowered.len());
    let mut last_space = true;
    for c in lowered.chars() {
        if c.is_alphanumeric() {
            out.push(c);
            last_space = false;
        } else if !last_space {
            out.push(' ');
            last_space = true;
        }
    }
    out.trim().to_string()
}

/// A search target with everything the matcher needs, computed once at index
/// time. Scoring a query then never normalizes, splits, or allocates.
#[derive(Debug, Clone, Default)]
pub struct Target {
    norm: String,
    tokens: Vec<(usize, usize)>,
    initials: String,
    char_len: i32,
    /// One bit per ascii letter and digit present in the target.
    mask: u64,
}

/// Marks the bit for `c`, or returns None for characters the gate ignores.
fn mask_bit(c: char) -> Option<u64> {
    match c {
        'a'..='z' => Some(1 << (c as u32 - 'a' as u32)),
        '0'..='9' => Some(1 << (26 + (c as u32 - '0' as u32))),
        _ => None,
    }
}

fn char_mask(text: &str) -> u64 {
    text.chars().filter_map(mask_bit).fold(0u64, |mask, bit| mask | bit)
}

impl Target {
    pub fn from_text(text: &str) -> Self {
        Self::from_normalized(normalize(text))
    }

    pub fn from_normalized(norm: String) -> Self {
        let tokens = tokenize(&norm);
        let initials = tokens
            .iter()
            .filter_map(|(start, _)| norm[*start..].chars().next())
            .collect();
        let char_len = norm.chars().count() as i32;
        let mask = char_mask(&norm);
        Self {
            norm,
            tokens,
            initials,
            char_len,
            mask,
        }
    }

    #[cfg(test)]
    pub fn text(&self) -> &str {
        &self.norm
    }

    fn token(&self, index: usize) -> &str {
        let (start, end) = self.tokens[index];
        &self.norm[start..end]
    }
}

fn tokenize(norm: &str) -> Vec<(usize, usize)> {
    let bytes = norm.as_bytes();
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut in_token = false;
    for (index, byte) in bytes.iter().enumerate() {
        if *byte == b' ' {
            if in_token {
                out.push((start, index));
                in_token = false;
            }
        } else if !in_token {
            start = index;
            in_token = true;
        }
    }
    if in_token {
        out.push((start, bytes.len()));
    }
    out
}

/// A query prepared once per search: normalized text plus its own tokens.
#[derive(Debug, Clone)]
pub struct Query {
    pub norm: String,
    tokens: Vec<String>,
    char_len: i32,
    /// Characters the query needs. Only meaningful when `ascii_only`.
    mask: u64,
    ascii_only: bool,
}

impl Query {
    pub fn new(raw: &str) -> Self {
        let norm = normalize(raw);
        let tokens = norm.split_whitespace().map(|t| t.to_string()).collect();
        let char_len = norm.chars().count() as i32;
        let ascii_only = norm
            .chars()
            .all(|c| c.is_ascii() && !c.is_ascii_punctuation() || c == ' ');
        let mask = if ascii_only { char_mask(&norm) } else { 0 };
        Self {
            norm,
            tokens,
            char_len,
            mask,
            ascii_only,
        }
    }

    /// True when every character the query needs exists in the target. Used to
    /// skip the subsequence scan for the overwhelming majority of candidates.
    fn can_be_subsequence_of(&self, target: &Target) -> bool {
        !self.ascii_only || (self.mask & !target.mask) == 0
    }

    pub fn multi_token(&self) -> bool {
        self.tokens.len() > 1
    }
}

#[cfg(test)]
pub fn score(query: &str, target: &str) -> Option<MatchScore> {
    score_target(&Query::new(query), &Target::from_text(target), true)
}

#[cfg(test)]
pub fn score_text(query: &str, target: &str, typo_tolerance: bool) -> Option<MatchScore> {
    score_target(
        &Query::new(query),
        &Target::from_text(target),
        typo_tolerance,
    )
}

pub fn score_target(query: &Query, target: &Target, typo_tolerance: bool) -> Option<MatchScore> {
    let q = query.norm.as_str();
    let t = target.norm.as_str();

    if q.is_empty() {
        return Some(MatchScore {
            score: 0,
            reason: "empty",
        });
    }
    if t.is_empty() {
        return None;
    }

    if q == t {
        return Some(MatchScore {
            score: 1000,
            reason: "exact",
        });
    }

    // A whole word that matches the query beats a longer title that merely
    // starts with it, which is what makes "chrome" pick Google Chrome instead
    // of "chrome_cart_db".
    // A whole word beats a partial one. Extra words in the title cost a little,
    // so "Google Chrome" outranks "chrome_cart_db" for the query "chrome".
    let mut word_exact: Option<(usize, i32)> = None;
    for index in 0..target.tokens.len() {
        if target.token(index) == q {
            let extra_words = target.tokens.len().saturating_sub(1) as i32;
            word_exact = Some((index, (900 - extra_words * 14).max(820)));
            break;
        }
    }

    if t.starts_with(q) {
        let penalty = (target.char_len - query.char_len).min(60).max(0);
        let score = 880 - penalty;
        return Some(MatchScore {
            score: word_exact.map_or(score, |(_, exact)| exact.max(score)),
            reason: "prefix",
        });
    }

    if let Some((_, score)) = word_exact {
        return Some(MatchScore {
            score,
            reason: "word",
        });
    }

    if !target.initials.is_empty() && target.initials.starts_with(q) {
        let penalty = (target.initials.chars().count() as i32 - query.char_len).min(40);
        return Some(MatchScore {
            score: 860 - penalty,
            reason: "initials",
        });
    }

    for index in 0..target.tokens.len() {
        let token = target.token(index);
        if token.starts_with(q) {
            let penalty = (token.chars().count() as i32 - query.char_len).min(50);
            let first_word_bonus = if index == 0 { 8 } else { 0 };
            return Some(MatchScore {
                score: 820 + first_word_bonus - penalty,
                reason: "word-prefix",
            });
        }
    }

    if let Some(pos) = t.find(q) {
        let penalty = (pos as i32).min(60);
        return Some(MatchScore {
            score: 740 - penalty,
            reason: "substring",
        });
    }

    if query.multi_token() {
        if let Some(score) = multi_token_score(query, target) {
            return Some(score);
        }
    }

    if typo_tolerance {
        if let Some(score) = typo_score(query, target) {
            return Some(score);
        }
    }

    if !query.can_be_subsequence_of(target) {
        return None;
    }
    subsequence_score(q, target)
}

fn multi_token_score(query: &Query, target: &Target) -> Option<MatchScore> {
    let mut total = 0i32;
    for query_token in &query.tokens {
        let qlen = query_token.chars().count();
        let mut best = 0i32;
        for index in 0..target.tokens.len() {
            let token = target.token(index);
            let tlen = token.chars().count() as i32;
            let value = if query_token == token {
                980
            } else if token.starts_with(query_token.as_str()) {
                860 - (tlen - qlen as i32).min(50)
            } else if token.contains(query_token.as_str()) {
                760 - (token.find(query_token.as_str()).unwrap_or(0) as i32).min(60)
            } else if qlen >= 3
                && (tlen - qlen as i32).abs() as usize
                    <= if qlen >= 8 { 2 } else { 1 }
                && strsim::damerau_levenshtein(query_token, token)
                    <= if qlen >= 8 { 2 } else { 1 }
            {
                // Typo inside a phrase: "gogle chrm" still finds Google Chrome.
                let distance = strsim::damerau_levenshtein(query_token, token);
                700 - distance as i32 * 45
            } else if qlen >= 3 && is_subsequence(query_token, token) {
                // Abbreviations such as "chrm" for "chrome".
                560
            } else {
                0
            };
            if value > best {
                best = value;
            }
        }
        if best == 0 {
            return None;
        }
        total += best;
    }
    let avg = total / query.tokens.len() as i32;
    Some(MatchScore {
        score: (600 + avg / 5).min(820),
        reason: if avg >= 940 { "tokens-exact" } else { "tokens" },
    })
}

fn is_subsequence(needle: &str, haystack: &str) -> bool {
    let mut chars = haystack.chars();
    needle
        .chars()
        .all(|wanted| chars.any(|candidate| candidate == wanted))
}

fn typo_score(query: &Query, target: &Target) -> Option<MatchScore> {
    if query.char_len < 4 || query.multi_token() {
        return None;
    }

    let max_distance: usize = if query.char_len >= 8 { 2 } else { 1 };
    let mut best: Option<(usize, i32)> = None;

    for index in 0..target.tokens.len() {
        let token = target.token(index);
        let token_len = token.chars().count() as i32;
        if token_len < 3 {
            continue;
        }
        // Cheap gate before the quadratic edit-distance pass.
        if (token_len - query.char_len).abs() as usize > max_distance {
            continue;
        }
        let distance = strsim::damerau_levenshtein(&query.norm, token);
        if distance <= max_distance {
            let score = 640 - distance as i32 * 55 - (token_len - query.char_len).abs().min(40);
            if best.map_or(true, |(best_distance, _)| distance < best_distance) {
                best = Some((distance, score));
            }
        }
    }

    best.map(|(_, score)| MatchScore {
        score,
        reason: "typo",
    })
}

fn subsequence_score(q: &str, target: &Target) -> Option<MatchScore> {
    let t = target.norm.as_str();
    // Every subsequence match must start somewhere; bail out cheaply when the
    // first query character is absent.
    let first = q.chars().next()?;
    if !t.contains(first) {
        return None;
    }

    let mut target_chars = t.char_indices();
    let mut gaps = 0usize;
    let mut last_index: Option<usize> = None;

    for qc in q.chars() {
        if qc == ' ' {
            continue;
        }
        let mut found = None;
        for (idx, tc) in target_chars.by_ref() {
            if tc == qc {
                found = Some(idx);
                break;
            }
        }
        let idx = found?;
        if let Some(prev) = last_index {
            gaps += idx.saturating_sub(prev + 1);
        }
        last_index = Some(idx);
    }

    let penalty = (gaps as i32 * 6).min(220) + (query_diff(q, target.char_len)).min(60);
    Some(MatchScore {
        score: (620 - penalty).max(360),
        reason: "fuzzy",
    })
}

fn query_diff(q: &str, target_len: i32) -> i32 {
    (q.chars().count() as i32 - target_len).abs()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn matched(query: &str, target: &str) -> MatchScore {
        score(query, target).unwrap_or(MatchScore {
            score: 0,
            reason: "none",
        })
    }

    fn check(query: &str, target: &str) {
        let result = score(query, target);
        assert!(result.is_some(), "{query:?} should match {target:?}");
    }

    #[test]
    fn exact_and_prefix_rank_high() {
        assert_eq!(matched("chrome", "chrome").score, 1000);
        assert!(matched("chrom", "Google Chrome").score > 700);
        assert!(matched("chrome", "Google Chrome").score > matched("chrome", "chrome_cart_db").score);
    }

    #[test]
    fn initials_and_tokens_match() {
        check("vsc", "Visual Studio Code");
        check("vs", "Visual Studio Code");
        check("code", "Visual Studio Code");
        check("calc", "Calculator");
        check("note", "Notepad");
        check("down", "Downloads");
        check("sett", "Settings");
        check("explo", "File Explorer");
    }

    #[test]
    fn typo_examples_match() {
        let result = score("gogle chrm", "Google Chrome");
        assert!(result.is_some());
        let typo = score("notpad", "Notepad");
        assert!(typo.is_some());
        assert_eq!(typo.unwrap().reason, "typo");
    }

    #[test]
    fn unicode_is_normalized() {
        check("cafe", "Café");
        assert_eq!(normalize("  Café  "), "cafe");
    }

    #[test]
    fn unrelated_query_does_not_match() {
        assert!(score("zzzzzz", "Google Chrome").is_none());
        assert!(score("qwerty", "Notepad").is_none());
    }

    #[test]
    fn target_precomputes_once() {
        let target = Target::from_text("Google Chrome");
        let query = Query::new("chrome");
        let a = score_target(&query, &target, true).unwrap();
        let b = score_target(&query, &target, true).unwrap();
        assert_eq!(a.score, b.score);
        assert_eq!(target.text(), "google chrome");
    }
}

//! Text normalisers shared by the sheet parsers and the platform matcher.

use std::collections::HashMap;
use std::sync::LazyLock;

use regex::Regex;

macro_rules! regex {
    ($name:ident, $pattern:expr) => {
        pub static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($pattern).unwrap());
    };
}

regex!(HEADER_SUFFIX, r"\s*-\s*[A-Za-z0-9]{8}\s*-\s*[^-]*$");
regex!(ZONE_PREFIX, r"(?i)^zone\s+");
regex!(EMPTY_GEO, r"(?i)^[-–—.]+$|^#?n/?a$");
regex!(SKIPPED_TEXT, r"(?i)^(skipped|-+)$");
regex!(STORE_CLOSED, r"(?i)store\s*closed");
regex!(KAPAN_AWAL, r"(?i)di[\s_]*awal");
regex!(KAPAN_TENGAH, r"(?i)di[\s_]*tengah");
regex!(KAPAN_AKHIR, r"(?i)di[\s_]*akhir");
regex!(KAPAN_TIDAK, r"(?i)tidak");
regex!(DIGITS, r"^\d+$");

/// Lowercased header without the StaffInc " - EMUYHAoA - Data Agent & Panel" suffix.
pub fn norm_header(header: &str) -> String {
    norm_text(&HEADER_SUFFIX.replace(header, "")).to_lowercase()
}

pub fn norm_text(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn fold(c: char) -> char {
    match c {
        'á' | 'à' | 'â' | 'ä' | 'ã' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'ö' | 'õ' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        c if c.is_ascii_alphanumeric() => c,
        _ => ' ',
    }
}

/// Accent-folded, lowercase, alphanumeric words separated by single spaces.
pub fn norm_key(value: &str) -> String {
    let folded: String = value.to_lowercase().chars().map(fold).collect();
    norm_text(&folded)
}

pub fn despace(key: &str) -> String {
    key.replace(' ', "")
}

/// Token-based Sørensen–Dice similarity of two normalised keys.
pub fn dice(a: &str, b: &str) -> f64 {
    let left: Vec<&str> = a.split(' ').collect();
    let right: Vec<&str> = b.split(' ').collect();
    let mut pool: HashMap<&str, usize> = HashMap::new();
    for token in &right {
        *pool.entry(token).or_default() += 1;
    }
    let mut hits = 0;
    for token in &left {
        if let Some(n) = pool.get_mut(token).filter(|n| **n > 0) {
            *n -= 1;
            hits += 1;
        }
    }
    (2 * hits) as f64 / (left.len() + right.len()) as f64
}

pub fn norm_zone(value: &str) -> String {
    ZONE_PREFIX.replace(&norm_text(value), "").into_owned()
}

/// Treats "-" and "#N/A" geography cells (padding rows at the end of a tracker) as empty.
pub fn norm_geo(value: &str) -> String {
    let text = norm_text(value);
    if EMPTY_GEO.is_match(&text) { String::new() } else { text }
}

pub fn norm_channel(value: &str) -> String {
    let channel = norm_geo(value);
    // The November 2026 tracker calls the Island channel "Booth".
    if channel.eq_ignore_ascii_case("booth") {
        "Island".to_owned()
    } else {
        channel
    }
}

pub fn valid_sub_id(value: &str) -> String {
    let text = norm_text(value);
    if DIGITS.is_match(&text) { text } else { String::new() }
}

/// Drops "SKIPPED" and dash placeholders from free-text answers.
pub fn clean_answer_text(value: &str) -> String {
    let text = norm_text(value);
    if SKIPPED_TEXT.is_match(&text) {
        String::new()
    } else {
        text
    }
}

/// When the ID was checked: 1 start, 2 midway, 3 end, 4 not asked, 0 unknown.
pub fn kapan_code(kapan: &str) -> u8 {
    if KAPAN_AWAL.is_match(kapan) {
        1
    } else if KAPAN_TENGAH.is_match(kapan) {
        2
    } else if KAPAN_AKHIR.is_match(kapan) {
        3
    } else if KAPAN_TIDAK.is_match(kapan) {
        4
    } else {
        0
    }
}

/// First column whose header contains one of the signatures, tried in order.
pub fn find_col(headers: &[String], sigs: &[&str], skip_photos: bool) -> Option<usize> {
    sigs.iter().find_map(|sig| {
        headers
            .iter()
            .position(|h| !h.is_empty() && !(skip_photos && h.starts_with("foto ")) && h.contains(sig))
    })
}

/// Some trackers have total rows above the header, so take the first of six rows with "Submission ID".
pub fn header_index(rows: &[Vec<String>]) -> usize {
    rows.iter()
        .take(6)
        .position(|row| row.iter().any(|cell| norm_header(cell) == "submission id"))
        .unwrap_or(0)
}

pub const MATCH_AUTO: f64 = 0.85;
pub const MATCH_REVIEW: f64 = 0.70;

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum MatchMode {
    Exact,
    Spacing,
    Fuzzy,
    Review,
    Unknown,
}

pub struct StoreMatch {
    pub key: Option<String>,
    pub score: f64,
    pub mode: MatchMode,
    pub candidate: Option<String>,
}

/// Index of normalised touchpoint keys for matching store names typed in reports.
pub struct StoreIndex {
    keys: Vec<String>,
    despaced: HashMap<String, String>,
}

impl StoreIndex {
    pub fn new(keys: impl IntoIterator<Item = String>) -> Self {
        let keys: Vec<String> = keys.into_iter().collect();
        let despaced = keys.iter().map(|k| (despace(k), k.clone())).collect();
        Self { keys, despaced }
    }

    /// Exact, then ignoring spaces, then token dice ≥ 0.85; 0.70–0.85 needs a human.
    pub fn find(&self, key: &str) -> StoreMatch {
        if self.keys.iter().any(|k| k == key) {
            return StoreMatch {
                key: Some(key.to_owned()),
                score: 1.0,
                mode: MatchMode::Exact,
                candidate: None,
            };
        }
        if let Some(found) = self.despaced.get(&despace(key)) {
            return StoreMatch {
                key: Some(found.clone()),
                score: 1.0,
                mode: MatchMode::Spacing,
                candidate: None,
            };
        }
        let mut best: Option<&String> = None;
        let mut best_score = 0.0;
        for candidate in &self.keys {
            let score = dice(key, candidate);
            if score > best_score {
                best_score = score;
                best = Some(candidate);
            }
        }
        let mode = if best_score >= MATCH_AUTO {
            MatchMode::Fuzzy
        } else if best_score >= MATCH_REVIEW {
            MatchMode::Review
        } else {
            MatchMode::Unknown
        };
        StoreMatch {
            key: (mode == MatchMode::Fuzzy).then(|| best.cloned()).flatten(),
            score: best_score,
            mode,
            candidate: best.cloned(),
        }
    }
}

pub fn parse_number(value: &str) -> f64 {
    let cleaned = value.trim().replacen(',', ".", 1);
    let numeric: String = cleaned
        .chars()
        .enumerate()
        .take_while(|(i, c)| c.is_ascii_digit() || *c == '.' || (*i == 0 && (*c == '-' || *c == '+')))
        .map(|(_, c)| c)
        .collect();
    numeric.parse().unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headers_drop_the_staffinc_suffix() {
        assert_eq!(norm_header("Nama Agent - EMUYHAoA - Data Agent & Panel"), "nama agent");
        assert_eq!(norm_header("  Submission   ID "), "submission id");
    }

    #[test]
    fn keys_fold_accents_and_punctuation() {
        assert_eq!(norm_key("Café_Plaza  Senayan!"), "cafe plaza senayan");
    }

    #[test]
    fn stores_match_exactly_without_spaces_or_fuzzily() {
        let index = StoreIndex::new(["plaza senayan".to_owned(), "grand indonesia lt 3".to_owned()]);
        assert_eq!(index.find("plaza senayan").mode, MatchMode::Exact);
        assert_eq!(index.find("plazasenayan").mode, MatchMode::Spacing);
        assert_eq!(index.find("somewhere else").mode, MatchMode::Unknown);
    }

    #[test]
    fn kapan_codes_follow_the_report_wording() {
        assert_eq!(kapan_code("Di awal percakapan"), 1);
        assert_eq!(kapan_code("di_tengah"), 2);
        assert_eq!(kapan_code("Tidak ditanyakan"), 4);
        assert_eq!(kapan_code(""), 0);
    }
}

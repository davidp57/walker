//! Fuzzy search key (TEC-011, BIZ-073): lower-case, accents stripped, only letters and digits, so
//! "HRHUB" matches "HR Hub" and "6149505" matches "N9/6149505/020".

use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

pub fn normalize_for_search(text: &str) -> String {
    text.nfd().filter(|c| !is_combining_mark(*c)).flat_map(char::to_lowercase).filter(|c| c.is_alphanumeric()).collect()
}

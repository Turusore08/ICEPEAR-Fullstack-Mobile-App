/// Normalize a candidate answer for case-insensitive, whitespace-trimmed comparison.
pub fn normalize_answer(input: &str) -> String {
    input
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// Check if `user_answer` matches any accepted variant.
pub fn is_answer_correct(user_answer: &str, accepted_variants: &[String]) -> bool {
    let normalized_user = normalize_answer(user_answer);
    if normalized_user.is_empty() {
        return false;
    }
    accepted_variants
        .iter()
        .any(|variant| normalize_answer(variant) == normalized_user)
}

/// Convert raw correct count (0..=40) to an approximate IELTS Academic Band Score.
pub fn raw_score_to_band(correct: u16) -> f32 {
    match correct {
        39..=40 => 9.0,
        37..=38 => 8.5,
        35..=36 => 8.0,
        33..=34 => 7.5,
        30..=32 => 7.0,
        27..=29 => 6.5,
        23..=26 => 6.0,
        19..=22 => 5.5,
        15..=18 => 5.0,
        13..=14 => 4.5,
        10..=12 => 4.0,
        8..=9 => 3.5,
        6..=7 => 3.0,
        4..=5 => 2.5,
        _ => 2.0,
    }
}

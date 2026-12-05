use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::models::{Domain, Group, Item, OptionItem, Suite, WidgetType};

/// Result of grading an unordered multi-selection question (`MCQ_PAIR_CHECKBOX`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PairGradeResult {
    pub matched_count: u16,
    pub max_score: u16,
    pub per_question_correct: Vec<bool>,
    pub is_fully_correct: bool,
}

/// Grading outcome for a single IELTS question number.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuestionGrade {
    pub question_number: u16,
    pub user_answer: String,
    pub accepted_answers: Vec<String>,
    pub is_correct: bool,
}

/// Grading outcome for a dataset [`Item`] (which may span 1 or more questions).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemGrade {
    pub row_index: u32,
    pub widget_type: WidgetType,
    pub correct_count: u16,
    pub max_score: u16,
    pub question_grades: Vec<QuestionGrade>,
}

/// Aggregated grading outcome for an entire objective IELTS [`Suite`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SuiteGrade {
    pub test_key: String,
    pub domain: Domain,
    pub raw_score: u16,
    pub total_questions: u16,
    pub band_score: Option<f32>,
    pub question_grades: Vec<QuestionGrade>,
}

/// Normalizes a candidate answer for case-insensitive, whitespace-collapsed comparison.
///
/// Trailing sentence punctuation (`.`, `,`, `;`) is trimmed so option labels and
/// answer keys that differ only by a trailing period match consistently, while
/// internal punctuation such as decimals (`4.95`) and hyphens (`sixty-nine`) is preserved.
pub fn normalize_answer(input: &str) -> String {
    let collapsed = input
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    collapsed
        .trim_end_matches(|c| matches!(c, '.' | ',' | ';'))
        .trim()
        .to_string()
}

/// Extracts `{{BLANK:n}}` indices in order of appearance from a prompt template.
pub fn parse_blank_indices(prompt_template: &str) -> Vec<usize> {
    let mut indices = Vec::new();
    let mut rest = prompt_template;

    while let Some(start) = rest.find("{{BLANK:") {
        let after_prefix = &rest[start + "{{BLANK:".len()..];
        if let Some(end) = after_prefix.find("}}") {
            let token = &after_prefix[..end];
            if let Ok(idx) = token.trim().parse::<usize>() {
                indices.push(idx);
            }
            rest = &after_prefix[end + "}}".len()..];
        } else {
            break;
        }
    }

    indices
}

/// Checks if `user_answer` matches any accepted variant after normalization.
pub fn is_answer_correct(user_answer: &str, accepted_variants: &[String]) -> bool {
    is_answer_correct_with_options(user_answer, accepted_variants, None)
}

/// Checks if `user_answer` matches any accepted variant, optionally resolving
/// option keys (`"A"`, `"B"`) and labels (`"FALSE"`, full option text) via `options`.
pub fn is_answer_correct_with_options(
    user_answer: &str,
    accepted_variants: &[String],
    options: Option<&[OptionItem]>,
) -> bool {
    let normalized_user = normalize_answer(user_answer);
    if normalized_user.is_empty() {
        return false;
    }

    let user_forms = expand_with_options(&normalized_user, options);

    accepted_variants.iter().any(|variant| {
        let normalized_variant = normalize_answer(variant);
        if normalized_variant.is_empty() {
            return false;
        }
        if user_forms.contains(&normalized_variant) {
            return true;
        }
        match options {
            Some(opts) => {
                let variant_forms = expand_with_options(&normalized_variant, Some(opts));
                user_forms.iter().any(|form| variant_forms.contains(form))
            }
            None => false,
        }
    })
}

/// Grades a multi-blank item (`{{BLANK:0}}`, `{{BLANK:1}}`, ...) position by position.
///
/// Missing entries in `user_answers` grade as `false`; extra entries beyond
/// `accepted_answers.len()` are ignored.
pub fn grade_multi_blank(
    user_answers: &[String],
    accepted_answers: &[Vec<String>],
    options: Option<&[OptionItem]>,
) -> Vec<bool> {
    accepted_answers
        .iter()
        .enumerate()
        .map(|(idx, variants)| match user_answers.get(idx) {
            Some(answer) => is_answer_correct_with_options(answer, variants, options),
            None => false,
        })
        .collect()
}

/// Grades an unordered multi-select question (`MCQ_PAIR_CHECKBOX`, e.g., "Choose TWO letters").
///
/// - Selection order does not affect correctness (`["B", "A"]` == `["A", "B"]`).
/// - Duplicate selections only count once (`["A", "A"]` scores at most 1).
/// - Selecting more distinct options than `accepted_pair.len()` invalidates the
///   attempt (returns 0 correct) to match official IELTS exam rules.
pub fn grade_mcq_pair(
    user_answers: &[String],
    accepted_pair: &[String],
    options: Option<&[OptionItem]>,
) -> PairGradeResult {
    let max_score = accepted_pair.len() as u16;
    if accepted_pair.is_empty() {
        return PairGradeResult {
            matched_count: 0,
            max_score: 0,
            per_question_correct: Vec::new(),
            is_fully_correct: true,
        };
    }

    // Deduplicate user selections by their canonical option key (if mapped) or normalized text.
    let mut distinct_user_answers: Vec<String> = Vec::new();
    let mut seen_canonical: HashSet<String> = HashSet::new();

    for raw in user_answers {
        let normalized = normalize_answer(raw);
        if normalized.is_empty() {
            continue;
        }
        let canonical = canonical_choice_token(&normalized, options);
        if seen_canonical.insert(canonical) {
            distinct_user_answers.push(normalized);
        }
    }

    // Submitting more distinct choices than allowed invalidates the pair response.
    if distinct_user_answers.len() > accepted_pair.len() {
        return PairGradeResult {
            matched_count: 0,
            max_score,
            per_question_correct: vec![false; accepted_pair.len()],
            is_fully_correct: false,
        };
    }

    let mut matched_accepted_indices: HashSet<usize> = HashSet::new();
    for user_choice in &distinct_user_answers {
        for (acc_idx, accepted) in accepted_pair.iter().enumerate() {
            if matched_accepted_indices.contains(&acc_idx) {
                continue;
            }
            if is_answer_correct_with_options(user_choice, std::slice::from_ref(accepted), options)
            {
                matched_accepted_indices.insert(acc_idx);
                break;
            }
        }
    }

    let matched_count = matched_accepted_indices.len() as u16;
    let per_question_correct = (0..accepted_pair.len())
        .map(|idx| idx < matched_accepted_indices.len())
        .collect();

    PairGradeResult {
        matched_count,
        max_score,
        per_question_correct,
        is_fully_correct: matched_count == max_score,
    }
}

/// Grades a single dataset [`Item`] within its parent [`Group`].
///
/// For `WidgetType::EssayEditor`, objective `max_score` is `0` because Writing tasks
/// are evaluated asynchronously by `crates/nlp-scorer`.
pub fn grade_item(group: &Group, item: &Item, user_responses: &[String]) -> ItemGrade {
    let options = item
        .mcq_options
        .as_deref()
        .or(group.shared_options.as_deref());

    match group.widget_type {
        WidgetType::EssayEditor => ItemGrade {
            row_index: item.row_index,
            widget_type: group.widget_type,
            correct_count: 0,
            max_score: 0,
            question_grades: Vec::new(),
        },
        WidgetType::McqPairCheckbox => {
            let accepted_pair = item
                .accepted_answers
                .first()
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            let pair_result = grade_mcq_pair(user_responses, accepted_pair, options);
            let question_count = item.question_numbers.len();
            let question_grades = item
                .question_numbers
                .iter()
                .enumerate()
                .map(|(idx, &question_number)| QuestionGrade {
                    question_number,
                    user_answer: user_responses.get(idx).cloned().unwrap_or_default(),
                    accepted_answers: accepted_pair.to_vec(),
                    is_correct: pair_result
                        .per_question_correct
                        .get(idx)
                        .copied()
                        .unwrap_or(false),
                })
                .collect();

            ItemGrade {
                row_index: item.row_index,
                widget_type: group.widget_type,
                correct_count: pair_result.matched_count.min(question_count as u16),
                max_score: question_count as u16,
                question_grades,
            }
        }
        WidgetType::FillInInlineText
        | WidgetType::FillInWordBankSelect
        | WidgetType::DiagramDotFillIn
        | WidgetType::McqSingleRadio
        | WidgetType::MatchingDropdown
        | WidgetType::TfngSegmented
        | WidgetType::YnngSegmented
        | WidgetType::MapLabeling
        | WidgetType::ShortAnswerText => {
            let results = grade_multi_blank(user_responses, &item.accepted_answers, options);
            let question_grades: Vec<QuestionGrade> = item
                .question_numbers
                .iter()
                .enumerate()
                .map(|(idx, &question_number)| QuestionGrade {
                    question_number,
                    user_answer: user_responses.get(idx).cloned().unwrap_or_default(),
                    accepted_answers: item.accepted_answers.get(idx).cloned().unwrap_or_default(),
                    is_correct: results.get(idx).copied().unwrap_or(false),
                })
                .collect();
            let correct_count = question_grades.iter().filter(|q| q.is_correct).count() as u16;
            let max_score = item.question_numbers.len() as u16;

            ItemGrade {
                row_index: item.row_index,
                widget_type: group.widget_type,
                correct_count,
                max_score,
                question_grades,
            }
        }
    }
}

/// Grades all objective items in a [`Suite`] given answers keyed by question number.
///
/// For `MCQ_PAIR_CHECKBOX` items (e.g. questions `[21, 22]`), callers may supply both
/// selections under the first question number (`21 => ["B", "D"]`) or split one per
/// question number (`21 => ["B"], 22 => ["D"]`); both formats are handled uniformly.
pub fn grade_suite(suite: &Suite, answers_by_question: &BTreeMap<u16, Vec<String>>) -> SuiteGrade {
    let mut raw_score = 0u16;
    let mut total_questions = 0u16;
    let mut question_grades = Vec::new();

    for section in &suite.sections {
        for group in &section.groups {
            for item in &group.items {
                let responses: Vec<String> = match group.widget_type {
                    WidgetType::McqPairCheckbox => item
                        .question_numbers
                        .iter()
                        .filter_map(|q| answers_by_question.get(q))
                        .flat_map(|vals| vals.iter().cloned())
                        .collect(),
                    _ => item
                        .question_numbers
                        .iter()
                        .map(|q| {
                            answers_by_question
                                .get(q)
                                .and_then(|vals| vals.first())
                                .cloned()
                                .unwrap_or_default()
                        })
                        .collect(),
                };

                let item_grade = grade_item(group, item, &responses);
                raw_score += item_grade.correct_count;
                total_questions += item_grade.max_score;
                question_grades.extend(item_grade.question_grades);
            }
        }
    }

    let band_score = raw_score_to_band_for_domain(suite.domain, raw_score);

    SuiteGrade {
        test_key: suite.test_key.clone(),
        domain: suite.domain,
        raw_score,
        total_questions,
        band_score,
        question_grades,
    }
}

/// Converts an IELTS **Listening** raw score (`0..=40`) to the official IELTS Band Score.
///
/// Scores above `40` are clamped to `40` (`9.0`).
pub const fn listening_raw_score_to_band(correct: u16) -> f32 {
    match correct {
        39.. => 9.0,
        37..=38 => 8.5,
        35..=36 => 8.0,
        32..=34 => 7.5,
        30..=31 => 7.0,
        26..=29 => 6.5,
        23..=25 => 6.0,
        18..=22 => 5.5,
        16..=17 => 5.0,
        13..=15 => 4.5,
        10..=12 => 4.0,
        8..=9 => 3.5,
        6..=7 => 3.0,
        4..=5 => 2.5,
        2..=3 => 2.0,
        1 => 1.5,
        0 => 0.0,
    }
}

/// Converts an IELTS **Academic Reading** raw score (`0..=40`) to the official IELTS Band Score.
///
/// Scores above `40` are clamped to `40` (`9.0`).
pub const fn academic_reading_raw_score_to_band(correct: u16) -> f32 {
    match correct {
        39.. => 9.0,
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
        2..=3 => 2.0,
        1 => 1.5,
        0 => 0.0,
    }
}

/// Converts a raw objective score (`0..=40`) to an IELTS Band Score for the given [`Domain`].
///
/// Returns `None` for [`Domain::Writing`], which is scored via the 4-criteria NLP rubric.
pub const fn raw_score_to_band_for_domain(domain: Domain, correct: u16) -> Option<f32> {
    match domain {
        Domain::Listening => Some(listening_raw_score_to_band(correct)),
        Domain::Reading => Some(academic_reading_raw_score_to_band(correct)),
        Domain::Writing => None,
    }
}

/// Backward-compatible alias that converts a raw score (`0..=40`) using the
/// Academic Reading IELTS Band Score table.
pub const fn raw_score_to_band(correct: u16) -> f32 {
    academic_reading_raw_score_to_band(correct)
}

fn expand_with_options(normalized: &str, options: Option<&[OptionItem]>) -> HashSet<String> {
    let mut forms = HashSet::new();
    forms.insert(normalized.to_string());

    if let Some(opts) = options {
        for opt in opts {
            let norm_key = normalize_answer(&opt.key);
            let norm_label = normalize_answer(&opt.label);

            if normalized == norm_key || option_label_matches(normalized, &norm_label) {
                if !norm_key.is_empty() {
                    forms.insert(norm_key);
                }
                if !norm_label.is_empty() {
                    forms.insert(norm_label);
                }
            }
        }
    }

    forms
}

fn canonical_choice_token(normalized: &str, options: Option<&[OptionItem]>) -> String {
    if let Some(opts) = options {
        for opt in opts {
            let norm_key = normalize_answer(&opt.key);
            let norm_label = normalize_answer(&opt.label);
            if normalized == norm_key || option_label_matches(normalized, &norm_label) {
                return norm_key;
            }
        }
    }
    normalized.to_string()
}

fn option_label_matches(candidate: &str, option_label: &str) -> bool {
    if candidate == option_label {
        return true;
    }

    // Handle minor source-dataset typos between option labels and answer keys
    // (e.g., missing space `"adifficult"` vs `"a difficult"`, or omitted leading `"a "`/`"the "`).
    let strip_spaces = |s: &str| s.chars().filter(|c| !c.is_whitespace()).collect::<String>();
    if !option_label.is_empty() && strip_spaces(candidate) == strip_spaces(option_label) {
        return true;
    }

    fn strip_leading_article(s: &str) -> &str {
        s.strip_prefix("a ")
            .or_else(|| s.strip_prefix("an "))
            .or_else(|| s.strip_prefix("the "))
            .unwrap_or(s)
    }
    let cand_no_article = strip_leading_article(candidate);
    let label_no_article = strip_leading_article(option_label);
    !label_no_article.is_empty() && cand_no_article == label_no_article
}

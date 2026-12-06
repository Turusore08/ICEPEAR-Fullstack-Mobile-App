use std::sync::OnceLock;

use shared::{
    grade_suite, parse_dataset_bytes, sort_suites, BookSortOrder, NormalizedDataset, PublicSuite,
    SuiteSummary,
};

use crate::components::widgets::AnswerMap;
use crate::screens::MockResultSummary;

/// Full normalized Cambridge 16-19 IELTS Academic question bank embedded into the mobile binary
/// so the Android APK runs 100% standalone without requiring a live backend server.
const EMBEDDED_QUESTION_BANK_JSON: &[u8] =
    include_bytes!("../../../data/generated/question-bank.normalized.json");

static QUESTION_BANK: OnceLock<NormalizedDataset> = OnceLock::new();

/// Returns the cached, sorted in-memory [`NormalizedDataset`] parsed once from the embedded JSON.
pub fn embedded_question_bank() -> &'static NormalizedDataset {
    QUESTION_BANK.get_or_init(|| {
        let mut dataset = parse_dataset_bytes(EMBEDDED_QUESTION_BANK_JSON)
            .expect("embedded question-bank.normalized.json must be valid");
        sort_suites(&mut dataset.suites, BookSortOrder::Descending);
        dataset
    })
}

/// Returns all 48 sorted Cambridge 16-19 suite summaries from the embedded question bank.
pub fn embedded_suite_summaries() -> Vec<SuiteSummary> {
    embedded_question_bank()
        .suites
        .iter()
        .map(SuiteSummary::from)
        .collect()
}

/// Returns a redacted [`PublicSuite`] for `test_key` from the embedded question bank.
pub fn embedded_public_suite(test_key: &str) -> Option<PublicSuite> {
    embedded_question_bank()
        .suites
        .iter()
        .find(|suite| suite.test_key == test_key)
        .map(PublicSuite::from)
}

/// Grades a Listening or Reading submission locally inside the mobile app using `shared::grader`.
pub fn grade_embedded_suite(test_key: &str, answers: &AnswerMap) -> Option<MockResultSummary> {
    let suite = embedded_question_bank()
        .suites
        .iter()
        .find(|suite| suite.test_key == test_key)?;
    let graded = grade_suite(suite, answers);

    Some(MockResultSummary {
        test_key: graded.test_key,
        domain: graded.domain,
        correct_count: graded.raw_score,
        total_questions: graded.total_questions,
        band_score: graded.band_score.unwrap_or(0.0),
        review: graded.question_grades,
    })
}

#[cfg(test)]
mod tests {
    use shared::Domain;

    use super::*;

    #[test]
    fn embeds_all_48_suites_with_real_media_urls_and_edge_cases() {
        let summaries = embedded_suite_summaries();
        assert_eq!(summaries.len(), 48);

        let c18_t1_pos = summaries
            .iter()
            .position(|s| s.test_key == "C18_T1_L")
            .unwrap();
        let c18_t2_pos = summaries
            .iter()
            .position(|s| s.test_key == "C18_T2_L")
            .unwrap();
        assert!(c18_t1_pos < c18_t2_pos);

        let listening = embedded_public_suite("C19_T1_L").expect("C19_T1_L must exist");
        assert_eq!(listening.domain, Domain::Listening);
        assert_eq!(listening.sections.len(), 4);
        assert!(listening
            .sections
            .iter()
            .all(|sec| sec.audio_url.as_deref().unwrap_or("").contains("kind=audio")));

        let c18_w = embedded_public_suite("C18_T1_W").expect("C18_T1_W must exist");
        assert_eq!(c18_w.sections.len(), 1);
        assert_eq!(c18_w.sections[0].code, "C18_T1_W_T1");
    }

    #[test]
    fn grades_real_embedded_listening_suite_standalone() {
        let suite = embedded_question_bank()
            .suites
            .iter()
            .find(|s| s.test_key == "C19_T1_L")
            .unwrap();

        let mut answers = AnswerMap::new();
        for section in &suite.sections {
            for group in &section.groups {
                for item in &group.items {
                    if group.widget_type == shared::WidgetType::McqPairCheckbox {
                        let pair = item.accepted_answers.first().cloned().unwrap_or_default();
                        if let Some(&first_q) = item.question_numbers.first() {
                            answers.insert(first_q, pair);
                        }
                    } else {
                        for (idx, &q_num) in item.question_numbers.iter().enumerate() {
                            if let Some(first_valid) =
                                item.accepted_answers.get(idx).and_then(|v| v.first())
                            {
                                answers.insert(q_num, vec![first_valid.clone()]);
                            }
                        }
                    }
                }
            }
        }

        let summary = grade_embedded_suite("C19_T1_L", &answers).expect("grading must succeed");
        assert_eq!(summary.correct_count, 40);
        assert_eq!(summary.total_questions, 40);
        assert!((summary.band_score - 9.0).abs() < f32::EPSILON);
    }
}

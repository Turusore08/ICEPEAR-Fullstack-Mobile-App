use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::grader::QuestionGrade;
use crate::models::{
    Domain, Group, Item, OptionItem, Section, SharedOptionDisplayMode, Suite, WidgetType,
};

/// Standard machine-readable error codes returned inside [`ApiErrorEnvelope`].
pub mod error_codes {
    pub const VALIDATION_ERROR: &str = "VALIDATION_ERROR";
    pub const UNAUTHORIZED: &str = "UNAUTHORIZED";
    pub const NOT_FOUND: &str = "NOT_FOUND";
    pub const CONFLICT: &str = "CONFLICT";
    pub const MEDIA_UNAVAILABLE: &str = "MEDIA_UNAVAILABLE";
    pub const INTERNAL_ERROR: &str = "INTERNAL_ERROR";
}

/// Inner payload of [`ApiErrorEnvelope`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiErrorBody {
    pub code: String,
    pub message: String,
}

/// Standard JSON error wrapper defined in `docs/API_CONTRACT.md`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiErrorEnvelope {
    pub error: ApiErrorBody,
}

impl ApiErrorEnvelope {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            error: ApiErrorBody {
                code: code.into(),
                message: message.into(),
            },
        }
    }
}

/// Request payload for `POST /api/v1/auth/login` (single-user owner login).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
}

/// Personal progress metrics embedded in [`UserProfile`].
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserProgressSummary {
    pub total_attempts: u32,
    pub completed_attempts: u32,
    pub writing_submissions: u32,
    pub average_listening_band: Option<f32>,
    pub average_reading_band: Option<f32>,
    pub average_writing_band: Option<f32>,
}

/// Owner profile returned by `GET /api/v1/auth/me` and embedded in [`AuthResponse`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserProfile {
    pub id: Uuid,
    pub name: String,
    pub email: String,
    pub target_band: f32,
    pub progress: UserProgressSummary,
}

/// Response payload for `POST /api/v1/auth/login`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthResponse {
    pub access_token: String,
    pub token_type: String,
    pub expires_in: u64,
    pub user: UserProfile,
}

/// Lightweight suite metadata returned by `GET /api/v1/suites` (without full `sections`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SuiteSummary {
    pub test_key: String,
    pub book: String,
    pub book_number: u16,
    pub test_number: u16,
    pub domain: Domain,
    pub total_questions: u16,
    pub section_count: usize,
}

impl From<&Suite> for SuiteSummary {
    fn from(suite: &Suite) -> Self {
        Self {
            test_key: suite.test_key.clone(),
            book: suite.book.clone(),
            book_number: suite.book_number,
            test_number: suite.test_number,
            domain: suite.domain,
            total_questions: suite.total_questions,
            section_count: suite.sections.len(),
        }
    }
}

/// Public exam item DTO that redacts `acceptedAnswers` and `rawCorrectAnswer`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicItem {
    pub row_index: u32,
    pub question_numbers: Vec<u16>,
    pub prompt_template: String,
    pub mcq_options: Option<Vec<OptionItem>>,
    pub data_incomplete: Option<bool>,
    pub warning_message: Option<String>,
}

impl From<&Item> for PublicItem {
    fn from(item: &Item) -> Self {
        Self {
            row_index: item.row_index,
            question_numbers: item.question_numbers.clone(),
            prompt_template: item.prompt_template.clone(),
            mcq_options: item.mcq_options.clone(),
            data_incomplete: item.data_incomplete,
            warning_message: item.warning_message.clone(),
        }
    }
}

/// Public question group DTO containing redacted [`PublicItem`] entries.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicGroup {
    pub group_id: String,
    pub code: String,
    pub domain: Domain,
    pub question_start: u16,
    pub question_end: u16,
    pub widget_type: WidgetType,
    pub group_title: Option<String>,
    pub instruction_text: String,
    pub image_url: Option<String>,
    pub shared_options: Option<Vec<OptionItem>>,
    pub shared_option_display_mode: Option<SharedOptionDisplayMode>,
    pub items: Vec<PublicItem>,
}

impl From<&Group> for PublicGroup {
    fn from(group: &Group) -> Self {
        Self {
            group_id: group.group_id.clone(),
            code: group.code.clone(),
            domain: group.domain,
            question_start: group.question_start,
            question_end: group.question_end,
            widget_type: group.widget_type,
            group_title: group.group_title.clone(),
            instruction_text: group.instruction_text.clone(),
            image_url: group.image_url.clone(),
            shared_options: group.shared_options.clone(),
            shared_option_display_mode: group.shared_option_display_mode,
            items: group.items.iter().map(PublicItem::from).collect(),
        }
    }
}

/// Public exam section DTO containing redacted [`PublicGroup`] entries.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicSection {
    pub code: String,
    pub book: String,
    pub book_number: u16,
    pub test_number: u16,
    pub domain: Domain,
    pub part_or_passage_number: u16,
    pub topic_label: String,
    pub title: String,
    pub passage_text: String,
    pub audio_url: Option<String>,
    pub question_start: u16,
    pub question_end: u16,
    pub total_questions: u16,
    pub groups: Vec<PublicGroup>,
}

impl From<&Section> for PublicSection {
    fn from(section: &Section) -> Self {
        Self {
            code: section.code.clone(),
            book: section.book.clone(),
            book_number: section.book_number,
            test_number: section.test_number,
            domain: section.domain,
            part_or_passage_number: section.part_or_passage_number,
            topic_label: section.topic_label.clone(),
            title: section.title.clone(),
            passage_text: section.passage_text.clone(),
            audio_url: section.audio_url.clone(),
            question_start: section.question_start,
            question_end: section.question_end,
            total_questions: section.total_questions,
            groups: section.groups.iter().map(PublicGroup::from).collect(),
        }
    }
}

/// Public exam suite returned by `GET /api/v1/suites/:testKey` without answer keys.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicSuite {
    pub test_key: String,
    pub book: String,
    pub book_number: u16,
    pub test_number: u16,
    pub domain: Domain,
    pub total_questions: u16,
    pub sections: Vec<PublicSection>,
}

impl From<&Suite> for PublicSuite {
    fn from(suite: &Suite) -> Self {
        Self {
            test_key: suite.test_key.clone(),
            book: suite.book.clone(),
            book_number: suite.book_number,
            test_number: suite.test_number,
            domain: suite.domain,
            total_questions: suite.total_questions,
            sections: suite.sections.iter().map(PublicSection::from).collect(),
        }
    }
}

/// Lifecycle status of an objective test attempt (`attempts.status`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AttemptStatus {
    InProgress,
    Completed,
}

/// Request payload for `POST /api/v1/attempts`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateAttemptRequest {
    pub test_key: String,
}

/// Response payload for `POST /api/v1/attempts`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateAttemptResponse {
    pub attempt_id: Uuid,
    pub test_key: String,
    pub domain: Domain,
    pub status: AttemptStatus,
    pub total_questions: u16,
    pub started_at: String,
}

/// User response for a single question number inside [`SubmitAttemptRequest`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnswerSubmission {
    pub question_number: u16,
    pub response: Vec<String>,
}

/// Request payload for `POST /api/v1/attempts/:attemptId/submit`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubmitAttemptRequest {
    pub answers: Vec<AnswerSubmission>,
}

impl SubmitAttemptRequest {
    /// Converts the answer list into the map expected by [`crate::grader::grade_suite`].
    pub fn to_answer_map(&self) -> BTreeMap<u16, Vec<String>> {
        let mut map = BTreeMap::new();
        for answer in &self.answers {
            map.insert(answer.question_number, answer.response.clone());
        }
        map
    }
}

/// Response payload for `POST /api/v1/attempts/:attemptId/submit`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttemptResult {
    pub attempt_id: Uuid,
    pub test_key: String,
    pub domain: Domain,
    pub status: AttemptStatus,
    pub correct_count: u16,
    pub total_questions: u16,
    pub band_score: f32,
    pub submitted_at: String,
    pub review: Vec<QuestionGrade>,
}

/// Async evaluation lifecycle status for Writing submissions (`writing_submissions.status`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WritingSubmissionStatus {
    Pending,
    Processing,
    Completed,
    Failed,
}

/// Request payload for `POST /api/v1/writing/submit`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WritingSubmitRequest {
    pub test_key: String,
    pub section_code: String,
    pub task_number: u8,
    pub essay_text: String,
}

/// Four official IELTS Writing rubric criteria plus rounded overall band score.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WritingScores {
    pub task_achievement_or_response: f32,
    pub coherence_and_cohesion: f32,
    pub lexical_resource: f32,
    pub grammatical_range_and_accuracy: f32,
    pub overall_band: f32,
}

/// Response payload for `POST /api/v1/writing/submit` (HTTP 202) and
/// `GET /api/v1/writing/submissions/:submissionId`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WritingSubmissionResponse {
    pub submission_id: Uuid,
    pub status: WritingSubmissionStatus,
    pub word_count: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scores: Option<WritingScores>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub feedback: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_message: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_suite() -> Suite {
        Suite {
            test_key: "C18_T3_R".to_string(),
            book: "Cambridge 18 Academy".to_string(),
            book_number: 18,
            test_number: 3,
            domain: Domain::Reading,
            total_questions: 40,
            sections: vec![Section {
                code: "C18_T3_R_P3".to_string(),
                book: "Cambridge 18 Academy".to_string(),
                book_number: 18,
                test_number: 3,
                domain: Domain::Reading,
                part_or_passage_number: 3,
                topic_label: "Passage 3".to_string(),
                title: "Sample Passage".to_string(),
                passage_text: "Academic text...".to_string(),
                audio_url: None,
                question_start: 27,
                question_end: 30,
                total_questions: 4,
                groups: vec![Group {
                    group_id: "C18_T3_R_P3_G1".to_string(),
                    code: "C18_T3_R_P3".to_string(),
                    domain: Domain::Reading,
                    question_start: 27,
                    question_end: 30,
                    widget_type: WidgetType::McqSingleRadio,
                    group_title: None,
                    instruction_text: "Choose the correct letter, A, B, C or D.".to_string(),
                    image_url: None,
                    shared_options: None,
                    shared_option_display_mode: None,
                    items: vec![Item {
                        row_index: 333,
                        question_numbers: vec![27],
                        prompt_template: "Question 27".to_string(),
                        accepted_answers: vec![vec!["C".to_string()]],
                        mcq_options: None,
                        raw_correct_answer: "C".to_string(),
                        data_incomplete: Some(true),
                        warning_message: Some("Options A-D missing in CSV.".to_string()),
                    }],
                }],
            }],
        }
    }

    #[test]
    fn serializes_api_error_envelope_matching_contract() {
        let envelope = ApiErrorEnvelope::new(
            error_codes::VALIDATION_ERROR,
            "Field essayText must not be empty",
        );
        let value = serde_json::to_value(&envelope).expect("should serialize");
        assert_eq!(
            value,
            serde_json::json!({
                "error": {
                    "code": "VALIDATION_ERROR",
                    "message": "Field essayText must not be empty"
                }
            })
        );

        let roundtrip: ApiErrorEnvelope =
            serde_json::from_value(value).expect("should deserialize");
        assert_eq!(roundtrip, envelope);
    }

    #[test]
    fn roundtrips_auth_and_user_profile_dtos() {
        let login = LoginRequest {
            email: "owner@icepear.local".to_string(),
            password: "secret".to_string(),
        };
        let login_json = serde_json::to_string(&login).expect("should serialize");
        assert_eq!(
            serde_json::from_str::<LoginRequest>(&login_json).expect("should deserialize"),
            login
        );

        let auth = AuthResponse {
            access_token: "tok_123".to_string(),
            token_type: "Bearer".to_string(),
            expires_in: 86_400,
            user: UserProfile {
                id: Uuid::nil(),
                name: "Owner".to_string(),
                email: "owner@icepear.local".to_string(),
                target_band: 8.0,
                progress: UserProgressSummary {
                    total_attempts: 12,
                    completed_attempts: 10,
                    writing_submissions: 4,
                    average_listening_band: Some(8.0),
                    average_reading_band: Some(7.5),
                    average_writing_band: Some(7.0),
                },
            },
        };
        let value = serde_json::to_value(&auth).expect("should serialize");
        assert_eq!(value["accessToken"], "tok_123");
        assert_eq!(value["tokenType"], "Bearer");
        assert_eq!(value["user"]["targetBand"], 8.0);
        assert_eq!(value["user"]["progress"]["completedAttempts"], 10);

        let roundtrip: AuthResponse = serde_json::from_value(value).expect("should deserialize");
        assert_eq!(roundtrip, auth);
    }

    #[test]
    fn converts_suite_to_summary_and_redacted_public_suite() {
        let suite = sample_suite();

        let summary = SuiteSummary::from(&suite);
        let summary_json = serde_json::to_value(&summary).expect("should serialize");
        assert_eq!(summary_json["testKey"], "C18_T3_R");
        assert_eq!(summary_json["sectionCount"], 1);
        assert!(summary_json.get("sections").is_none());

        let public_suite = PublicSuite::from(&suite);
        let serialized = serde_json::to_string(&public_suite).expect("should serialize");
        assert!(!serialized.contains("acceptedAnswers"));
        assert!(!serialized.contains("rawCorrectAnswer"));

        let public_item = &public_suite.sections[0].groups[0].items[0];
        assert_eq!(public_item.row_index, 333);
        assert_eq!(public_item.data_incomplete, Some(true));
        assert_eq!(
            public_item.warning_message.as_deref(),
            Some("Options A-D missing in CSV.")
        );
    }

    #[test]
    fn parses_submit_attempt_request_and_roundtrips_attempt_result() {
        let req_json = r#"{
            "answers": [
                { "questionNumber": 1, "response": ["69"] },
                { "questionNumber": 21, "response": ["B", "E"] }
            ]
        }"#;
        let req: SubmitAttemptRequest =
            serde_json::from_str(req_json).expect("request should parse");
        let answer_map = req.to_answer_map();
        assert_eq!(answer_map.get(&1), Some(&vec!["69".to_string()]));
        assert_eq!(
            answer_map.get(&21),
            Some(&vec!["B".to_string(), "E".to_string()])
        );

        let result = AttemptResult {
            attempt_id: Uuid::nil(),
            test_key: "C19_T1_L".to_string(),
            domain: Domain::Listening,
            status: AttemptStatus::Completed,
            correct_count: 36,
            total_questions: 40,
            band_score: 8.0,
            submitted_at: "2026-12-05T12:00:00Z".to_string(),
            review: vec![QuestionGrade {
                question_number: 1,
                user_answer: "69".to_string(),
                accepted_answers: vec!["69".to_string(), "sixty-nine".to_string()],
                is_correct: true,
            }],
        };
        let value = serde_json::to_value(&result).expect("should serialize");
        assert_eq!(value["status"], "completed");
        assert_eq!(value["bandScore"], 8.0);
        assert_eq!(value["review"][0]["isCorrect"], true);

        let roundtrip: AttemptResult = serde_json::from_value(value).expect("should deserialize");
        assert_eq!(roundtrip, result);
    }

    #[test]
    fn matches_writing_submit_and_polling_contracts() {
        let req_json = r#"{
            "testKey": "C19_T1_W",
            "sectionCode": "C19_T1_W_T1",
            "taskNumber": 1,
            "essayText": "The chart illustrates..."
        }"#;
        let req: WritingSubmitRequest =
            serde_json::from_str(req_json).expect("writing submit request should parse");
        assert_eq!(req.test_key, "C19_T1_W");
        assert_eq!(req.section_code, "C19_T1_W_T1");
        assert_eq!(req.task_number, 1);

        // HTTP 202 pending response omits optional scores/feedback/errorMessage.
        let pending = WritingSubmissionResponse {
            submission_id: Uuid::nil(),
            status: WritingSubmissionStatus::Pending,
            word_count: 172,
            scores: None,
            feedback: None,
            error_message: None,
        };
        let pending_value = serde_json::to_value(&pending).expect("should serialize");
        assert_eq!(pending_value["status"], "pending");
        assert_eq!(pending_value["wordCount"], 172);
        assert!(pending_value.get("scores").is_none());
        assert!(pending_value.get("feedback").is_none());
        assert!(pending_value.get("errorMessage").is_none());

        // Completed polling response includes 4-criteria scores and feedback.
        let completed = WritingSubmissionResponse {
            submission_id: Uuid::nil(),
            status: WritingSubmissionStatus::Completed,
            word_count: 172,
            scores: Some(WritingScores {
                task_achievement_or_response: 7.0,
                coherence_and_cohesion: 7.0,
                lexical_resource: 6.5,
                grammatical_range_and_accuracy: 7.0,
                overall_band: 7.0,
            }),
            feedback: Some(vec!["Strengthen overview comparisons.".to_string()]),
            error_message: None,
        };
        let completed_value = serde_json::to_value(&completed).expect("should serialize");
        assert_eq!(completed_value["status"], "completed");
        assert_eq!(completed_value["scores"]["taskAchievementOrResponse"], 7.0);
        assert_eq!(completed_value["scores"]["lexicalResource"], 6.5);
        assert_eq!(completed_value["scores"]["overallBand"], 7.0);

        let roundtrip: WritingSubmissionResponse =
            serde_json::from_value(completed_value).expect("should deserialize");
        assert_eq!(roundtrip, completed);
    }
}

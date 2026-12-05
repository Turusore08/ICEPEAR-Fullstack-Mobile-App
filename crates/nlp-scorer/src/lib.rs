use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ScorerError {
    #[error("model directory not configured or missing: {0}")]
    ModelUnavailable(String),
    #[error("essay text is empty")]
    EmptyEssay,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WritingSubmissionInput {
    pub task_number: u8,
    pub prompt_text: String,
    pub essay_text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BandScoreBreakdown {
    pub task_achievement_or_response: f32,
    pub coherence_and_cohesion: f32,
    pub lexical_resource: f32,
    pub grammatical_range_and_accuracy: f32,
    pub overall_band: f32,
    pub word_count: usize,
    pub feedback: Vec<String>,
}

pub trait WritingScorer: Send + Sync {
    fn score(&self, input: &WritingSubmissionInput) -> Result<BandScoreBreakdown, ScorerError>;
}

pub fn count_words(text: &str) -> usize {
    text.split_whitespace().count()
}

/// Placeholder scorer for UI & queue integration before wiring the real NLP model in `models/`.
pub struct MockWritingScorer;

impl WritingScorer for MockWritingScorer {
    fn score(&self, input: &WritingSubmissionInput) -> Result<BandScoreBreakdown, ScorerError> {
        let word_count = count_words(&input.essay_text);
        if word_count == 0 {
            return Err(ScorerError::EmptyEssay);
        }

        let min_words = if input.task_number == 1 { 150 } else { 250 };
        let base_band = if word_count >= min_words { 7.0 } else { 5.5 };

        Ok(BandScoreBreakdown {
            task_achievement_or_response: base_band,
            coherence_and_cohesion: base_band,
            lexical_resource: base_band,
            grammatical_range_and_accuracy: base_band,
            overall_band: base_band,
            word_count,
            feedback: vec![format!(
                "Word count: {} (recommended minimum: {}). Replace MockWritingScorer with the NLP model in models/.",
                word_count, min_words
            )],
        })
    }
}

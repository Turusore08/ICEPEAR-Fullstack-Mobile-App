pub mod pdf;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use pdf::{
    export_writing_pdf_to_file, generate_writing_pdf_bytes, recommended_min_words,
    sanitize_pdf_text, wrap_text_lines, PdfExportError, WritingPdfDocument, WritingPdfImage,
};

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

/// Lightweight fallback scorer kept for backward compatibility; primary Writing review
/// exports an A4 PDF (prompt + passage + image + essay) via [`generate_writing_pdf_bytes`]
/// for direct AI or human mentor evaluation.
pub struct MockWritingScorer;

impl WritingScorer for MockWritingScorer {
    fn score(&self, input: &WritingSubmissionInput) -> Result<BandScoreBreakdown, ScorerError> {
        let word_count = count_words(&input.essay_text);
        if word_count == 0 {
            return Err(ScorerError::EmptyEssay);
        }

        let min_words = recommended_min_words(input.task_number);
        let base_band = if word_count >= min_words { 7.0 } else { 5.5 };

        Ok(BandScoreBreakdown {
            task_achievement_or_response: base_band,
            coherence_and_cohesion: base_band,
            lexical_resource: base_band,
            grammatical_range_and_accuracy: base_band,
            overall_band: base_band,
            word_count,
            feedback: vec![format!(
                "Word count: {} (recommended minimum: {}). Export your Writing PDF to share with your AI or mentor.",
                word_count, min_words
            )],
        })
    }
}

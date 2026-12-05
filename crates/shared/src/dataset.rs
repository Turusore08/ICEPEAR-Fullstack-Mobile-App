use std::cmp::Ordering;
use std::fs;
use std::path::{Path, PathBuf};

use thiserror::Error;

use crate::models::{Domain, NormalizedDataset, Suite};

/// Relative path from the workspace root to the normalized IELTS question bank.
pub const DEFAULT_DATASET_RELATIVE_PATH: &str = "data/generated/question-bank.normalized.json";

/// Fallback choices mandated by `DATA_SCHEMA.md` for `dataIncomplete` MCQ items.
pub const DATA_INCOMPLETE_FALLBACK_OPTIONS: [&str; 4] = ["A", "B", "C", "D"];

/// Errors returned while loading or parsing the normalized IELTS dataset.
#[derive(Debug, Error)]
pub enum DatasetError {
    #[error("failed to read dataset file '{path}': {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to parse normalized dataset JSON: {0}")]
    Parse(#[from] serde_json::Error),
}

/// Ordering direction for Cambridge book numbers when sorting suites.
///
/// Within each book, `test_number` is always sorted ascending (`T1` before `T2`)
/// and domains follow the canonical IELTS order (`LISTENING`, `READING`, `WRITING`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BookSortOrder {
    /// Book 16 -> 17 -> 18 -> 19.
    Ascending,
    /// Book 19 -> 18 -> 17 -> 16.
    Descending,
}

/// Aggregated structural counts computed from a [`NormalizedDataset`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DatasetStats {
    pub suite_count: usize,
    pub section_count: usize,
    pub group_count: usize,
    pub item_count: usize,
    pub total_questions: usize,
    pub audio_count: usize,
    pub image_count: usize,
}

/// Returns the canonical IELTS domain sort rank (`Listening` < `Reading` < `Writing`).
pub const fn domain_sort_rank(domain: Domain) -> u8 {
    match domain {
        Domain::Listening => 0,
        Domain::Reading => 1,
        Domain::Writing => 2,
    }
}

/// Parses a [`NormalizedDataset`] from a JSON string.
pub fn parse_dataset_str(json: &str) -> Result<NormalizedDataset, DatasetError> {
    serde_json::from_str(json).map_err(DatasetError::from)
}

/// Parses a [`NormalizedDataset`] from a UTF-8 JSON byte slice.
pub fn parse_dataset_bytes(bytes: &[u8]) -> Result<NormalizedDataset, DatasetError> {
    serde_json::from_slice(bytes).map_err(DatasetError::from)
}

/// Loads and parses a [`NormalizedDataset`] from a file on disk.
pub fn load_dataset_from_path(path: impl AsRef<Path>) -> Result<NormalizedDataset, DatasetError> {
    let path_ref = path.as_ref();
    let contents = fs::read_to_string(path_ref).map_err(|source| DatasetError::Io {
        path: path_ref.to_path_buf(),
        source,
    })?;
    parse_dataset_str(&contents)
}

/// Loads a [`NormalizedDataset`] from disk and sorts its suites deterministically.
pub fn load_sorted_dataset_from_path(
    path: impl AsRef<Path>,
    book_order: BookSortOrder,
) -> Result<NormalizedDataset, DatasetError> {
    let mut dataset = load_dataset_from_path(path)?;
    dataset.sort_suites(book_order);
    Ok(dataset)
}

/// Compares two suites by `(book_number [ASC|DESC], test_number ASC, domain, test_key)`.
pub fn compare_suites(a: &Suite, b: &Suite, book_order: BookSortOrder) -> Ordering {
    let book_cmp = match book_order {
        BookSortOrder::Ascending => a.book_number.cmp(&b.book_number),
        BookSortOrder::Descending => b.book_number.cmp(&a.book_number),
    };

    book_cmp
        .then_with(|| a.test_number.cmp(&b.test_number))
        .then_with(|| domain_sort_rank(a.domain).cmp(&domain_sort_rank(b.domain)))
        .then_with(|| a.test_key.cmp(&b.test_key))
}

/// Sorts a slice of suites in place by `(book_number [ASC|DESC], test_number ASC, domain)`.
pub fn sort_suites(suites: &mut [Suite], book_order: BookSortOrder) {
    suites.sort_by(|a, b| compare_suites(a, b, book_order));
}

/// Returns a new `Vec<Suite>` sorted by `(book_number [ASC|DESC], test_number ASC, domain)`.
pub fn sorted_suites(suites: &[Suite], book_order: BookSortOrder) -> Vec<Suite> {
    let mut cloned = suites.to_vec();
    sort_suites(&mut cloned, book_order);
    cloned
}

impl NormalizedDataset {
    /// Parses a [`NormalizedDataset`] from a JSON string.
    pub fn from_json_str(json: &str) -> Result<Self, DatasetError> {
        parse_dataset_str(json)
    }

    /// Loads and parses a [`NormalizedDataset`] from a JSON file path.
    pub fn from_path(path: impl AsRef<Path>) -> Result<Self, DatasetError> {
        load_dataset_from_path(path)
    }

    /// Sorts `self.suites` in place by `(book_number [ASC|DESC], test_number ASC, domain)`.
    pub fn sort_suites(&mut self, book_order: BookSortOrder) {
        sort_suites(&mut self.suites, book_order);
    }

    /// Consumes `self`, sorts its suites, and returns the sorted dataset.
    pub fn with_sorted_suites(mut self, book_order: BookSortOrder) -> Self {
        self.sort_suites(book_order);
        self
    }

    /// Looks up a suite by its unique `test_key` (e.g. `"C18_T1_W"`).
    pub fn find_suite(&self, test_key: &str) -> Option<&Suite> {
        self.suites.iter().find(|suite| suite.test_key == test_key)
    }

    /// Computes aggregate structural and media counts across the dataset.
    pub fn stats(&self) -> DatasetStats {
        let mut section_count = 0usize;
        let mut group_count = 0usize;
        let mut item_count = 0usize;
        let mut total_questions = 0usize;
        let mut audio_count = 0usize;
        let mut image_count = 0usize;

        for suite in &self.suites {
            total_questions += usize::from(suite.total_questions);
            section_count += suite.sections.len();

            for section in &suite.sections {
                if section.audio_url.is_some() {
                    audio_count += 1;
                }
                group_count += section.groups.len();

                for group in &section.groups {
                    if group.image_url.is_some() {
                        image_count += 1;
                    }
                    item_count += group.items.len();
                }
            }
        }

        DatasetStats {
            suite_count: self.suites.len(),
            section_count,
            group_count,
            item_count,
            total_questions,
            audio_count,
            image_count,
        }
    }
}

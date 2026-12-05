use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use shared::{
    compare_suites, load_sorted_dataset_from_path, BookSortOrder, DatasetError, Domain,
    NormalizedDataset, PublicSuite, Suite, SuiteSummary,
};

use sqlx::PgPool;

use crate::auth::AuthState;
use crate::routes::attempts::{AttemptStore, InMemoryAttemptStore, PgAttemptStore};
use crate::routes::media::{GoogleDriveMediaSource, MediaSource};
use crate::routes::writing::{InMemoryWritingStore, PgWritingStore, WritingStore};

/// Read-only in-memory cache of `data/generated/question-bank.normalized.json`.
///
/// Loaded once at server startup so catalog queries and objective grading run
/// without hitting disk or mutating source data.
#[derive(Debug)]
pub struct QuestionBankCache {
    dataset: NormalizedDataset,
    index_by_key: HashMap<String, usize>,
}

impl QuestionBankCache {
    /// Loads and sorts the normalized question bank from `path` into memory.
    pub fn load_from_path(path: impl AsRef<Path>) -> Result<Self, DatasetError> {
        let dataset = load_sorted_dataset_from_path(path, BookSortOrder::Descending)?;
        Ok(Self::from_dataset(dataset))
    }

    /// Builds a read-only cache from an already-parsed [`NormalizedDataset`].
    pub fn from_dataset(mut dataset: NormalizedDataset) -> Self {
        dataset.sort_suites(BookSortOrder::Descending);
        let index_by_key = dataset
            .suites
            .iter()
            .enumerate()
            .map(|(idx, suite)| (suite.test_key.clone(), idx))
            .collect();
        Self {
            dataset,
            index_by_key,
        }
    }

    /// Returns total cached suites count.
    pub fn suite_count(&self) -> usize {
        self.dataset.suites.len()
    }

    /// Lists filtered [`SuiteSummary`] entries sorted deterministically by
    /// `(book_number [ASC|DESC], test_number ASC, domain)`.
    pub fn list_summaries(
        &self,
        book: Option<u16>,
        domain: Option<Domain>,
        book_order: BookSortOrder,
    ) -> Vec<SuiteSummary> {
        let mut matched: Vec<&Suite> = self
            .dataset
            .suites
            .iter()
            .filter(|suite| {
                book.map(|b| suite.book_number == b).unwrap_or(true)
                    && domain.map(|d| suite.domain == d).unwrap_or(true)
            })
            .collect();

        matched.sort_by(|a, b| compare_suites(a, b, book_order));
        matched.into_iter().map(SuiteSummary::from).collect()
    }

    /// Looks up the full internal [`Suite`] (including answer keys for server-side grading).
    pub fn find_suite(&self, test_key: &str) -> Option<&Suite> {
        let &idx = self.index_by_key.get(test_key)?;
        self.dataset.suites.get(idx)
    }

    /// Looks up a redacted [`PublicSuite`] without `acceptedAnswers` or `rawCorrectAnswer`.
    pub fn find_public_suite(&self, test_key: &str) -> Option<PublicSuite> {
        self.find_suite(test_key).map(PublicSuite::from)
    }
}

/// Shared application state injected into ICEPEAR Axum routes.
#[derive(Clone)]
pub struct AppState {
    pub auth: AuthState,
    pub question_bank: Arc<QuestionBankCache>,
    pub media: Arc<dyn MediaSource>,
    pub attempts: Arc<dyn AttemptStore>,
    pub writing: Arc<dyn WritingStore>,
}

impl AppState {
    pub fn new(auth: AuthState, question_bank: Arc<QuestionBankCache>) -> Self {
        Self {
            auth,
            question_bank,
            media: Arc::new(GoogleDriveMediaSource::from_env()),
            attempts: Arc::new(InMemoryAttemptStore::new()),
            writing: Arc::new(InMemoryWritingStore::new()),
        }
    }

    pub fn from_pg_pool(
        pool: PgPool,
        auth: AuthState,
        question_bank: Arc<QuestionBankCache>,
    ) -> Self {
        Self {
            auth,
            question_bank,
            media: Arc::new(GoogleDriveMediaSource::from_env()),
            attempts: Arc::new(PgAttemptStore::new(pool.clone())),
            writing: Arc::new(PgWritingStore::new(pool)),
        }
    }

    pub fn with_media(
        auth: AuthState,
        question_bank: Arc<QuestionBankCache>,
        media: Arc<dyn MediaSource>,
    ) -> Self {
        Self {
            auth,
            question_bank,
            media,
            attempts: Arc::new(InMemoryAttemptStore::new()),
            writing: Arc::new(InMemoryWritingStore::new()),
        }
    }
}

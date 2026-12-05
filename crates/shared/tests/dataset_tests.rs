use std::collections::BTreeMap;
use std::path::PathBuf;

use shared::{
    domain_sort_rank, load_dataset_from_path, load_sorted_dataset_from_path, parse_dataset_bytes,
    parse_dataset_str, sorted_suites, BookSortOrder, DatasetError, Domain, NormalizedDataset,
    WidgetType, DATA_INCOMPLETE_FALLBACK_OPTIONS, DEFAULT_DATASET_RELATIVE_PATH,
};

fn dataset_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(DEFAULT_DATASET_RELATIVE_PATH)
}

#[test]
fn deserializes_full_question_bank_and_matches_schema_counts() {
    let dataset =
        NormalizedDataset::from_path(dataset_path()).expect("normalized dataset should parse");

    assert!(!dataset.generated_at.is_empty());
    assert_eq!(dataset.total_rows_processed, 806);

    let stats = dataset.stats();
    assert_eq!(stats.suite_count, 48);
    assert_eq!(stats.section_count, 143);
    assert_eq!(stats.group_count, 288);
    assert_eq!(stats.item_count, 806);
    assert_eq!(stats.total_questions, 1311);
    assert_eq!(stats.audio_count, 64);
    assert_eq!(stats.image_count, 23);

    let listening_count = dataset
        .suites
        .iter()
        .filter(|suite| suite.domain == Domain::Listening)
        .count();
    let reading_count = dataset
        .suites
        .iter()
        .filter(|suite| suite.domain == Domain::Reading)
        .count();
    let writing_count = dataset
        .suites
        .iter()
        .filter(|suite| suite.domain == Domain::Writing)
        .count();
    assert_eq!(listening_count, 16);
    assert_eq!(reading_count, 16);
    assert_eq!(writing_count, 16);
}

#[test]
fn verifies_all_eleven_widget_types_and_media_urls() {
    let dataset = load_dataset_from_path(dataset_path()).expect("dataset should load");

    let mut widget_counts: BTreeMap<&'static str, usize> = BTreeMap::new();

    for suite in &dataset.suites {
        for section in &suite.sections {
            if let Some(audio_url) = &section.audio_url {
                assert!(
                    audio_url.starts_with("/api/media/") && audio_url.ends_with("?kind=audio"),
                    "unexpected audio URL format: {audio_url}"
                );
            }

            for group in &section.groups {
                if let Some(image_url) = &group.image_url {
                    assert!(
                        image_url.starts_with("/api/media/") && image_url.ends_with("?kind=image"),
                        "unexpected image URL format: {image_url}"
                    );
                }

                let key = match group.widget_type {
                    WidgetType::FillInInlineText => "FILL_IN_INLINE_TEXT",
                    WidgetType::McqPairCheckbox => "MCQ_PAIR_CHECKBOX",
                    WidgetType::MatchingDropdown => "MATCHING_DROPDOWN",
                    WidgetType::McqSingleRadio => "MCQ_SINGLE_RADIO",
                    WidgetType::EssayEditor => "ESSAY_EDITOR",
                    WidgetType::TfngSegmented => "TFNG_SEGMENTED",
                    WidgetType::YnngSegmented => "YNNG_SEGMENTED",
                    WidgetType::FillInWordBankSelect => "FILL_IN_WORD_BANK_SELECT",
                    WidgetType::MapLabeling => "MAP_LABELING",
                    WidgetType::ShortAnswerText => "SHORT_ANSWER_TEXT",
                    WidgetType::DiagramDotFillIn => "DIAGRAM_DOT_FILL_IN",
                };
                *widget_counts.entry(key).or_insert(0) += 1;
            }
        }
    }

    assert_eq!(widget_counts.len(), 11);
    assert_eq!(widget_counts["FILL_IN_INLINE_TEXT"], 65);
    assert_eq!(widget_counts["MCQ_PAIR_CHECKBOX"], 49);
    assert_eq!(widget_counts["MATCHING_DROPDOWN"], 48);
    assert_eq!(widget_counts["MCQ_SINGLE_RADIO"], 42);
    assert_eq!(widget_counts["ESSAY_EDITOR"], 31);
    assert_eq!(widget_counts["TFNG_SEGMENTED"], 19);
    assert_eq!(widget_counts["YNNG_SEGMENTED"], 14);
    assert_eq!(widget_counts["FILL_IN_WORD_BANK_SELECT"], 13);
    assert_eq!(widget_counts["MAP_LABELING"], 4);
    assert_eq!(widget_counts["SHORT_ANSWER_TEXT"], 2);
    assert_eq!(widget_counts["DIAGRAM_DOT_FILL_IN"], 1);
}

#[test]
fn sorts_suites_with_c18_t1_before_c18_t2_for_both_book_orders() {
    let raw_dataset = load_dataset_from_path(dataset_path()).expect("dataset should load");

    // Confirm raw JSON has the documented Cambridge 18 out-of-order anomaly.
    let raw_c18_t2 = raw_dataset
        .suites
        .iter()
        .position(|s| s.test_key == "C18_T2_L")
        .expect("C18_T2_L must exist");
    let raw_c18_t1 = raw_dataset
        .suites
        .iter()
        .position(|s| s.test_key == "C18_T1_L")
        .expect("C18_T1_L must exist");
    assert!(raw_c18_t2 < raw_c18_t1);

    // Ascending book order: book 16..=19, test 1..=4, domain L->R->W.
    let asc = sorted_suites(&raw_dataset.suites, BookSortOrder::Ascending);
    assert_eq!(asc.first().map(|s| s.test_key.as_str()), Some("C16_T1_L"));
    assert_eq!(asc.last().map(|s| s.test_key.as_str()), Some("C19_T4_W"));

    for pair in asc.windows(2) {
        let left = (
            pair[0].book_number,
            pair[0].test_number,
            domain_sort_rank(pair[0].domain),
        );
        let right = (
            pair[1].book_number,
            pair[1].test_number,
            domain_sort_rank(pair[1].domain),
        );
        assert!(left < right, "ascending order violated: {left:?} vs {right:?}");
    }

    let asc_c18_keys: Vec<&str> = asc
        .iter()
        .filter(|s| s.book_number == 18)
        .map(|s| s.test_key.as_str())
        .collect();
    assert_eq!(
        asc_c18_keys,
        vec![
            "C18_T1_L", "C18_T1_R", "C18_T1_W", "C18_T2_L", "C18_T2_R", "C18_T2_W", "C18_T3_L",
            "C18_T3_R", "C18_T3_W", "C18_T4_L", "C18_T4_R", "C18_T4_W",
        ]
    );

    // Descending book order: book 19..=16, test STILL 1..=4, domain L->R->W.
    let desc_dataset = load_sorted_dataset_from_path(dataset_path(), BookSortOrder::Descending)
        .expect("sorted dataset should load");
    assert_eq!(
        desc_dataset.suites.first().map(|s| s.test_key.as_str()),
        Some("C19_T1_L")
    );
    assert_eq!(
        desc_dataset.suites.last().map(|s| s.test_key.as_str()),
        Some("C16_T4_W")
    );

    let desc_c18_keys: Vec<&str> = desc_dataset
        .suites
        .iter()
        .filter(|s| s.book_number == 18)
        .map(|s| s.test_key.as_str())
        .collect();
    assert_eq!(desc_c18_keys, asc_c18_keys);
}

#[test]
fn verifies_c18_t1_w_single_section_edge_case() {
    let dataset = load_dataset_from_path(dataset_path()).expect("dataset should load");

    let c18_t1_w = dataset
        .find_suite("C18_T1_W")
        .expect("C18_T1_W suite must exist");
    assert_eq!(c18_t1_w.domain, Domain::Writing);
    assert_eq!(c18_t1_w.book_number, 18);
    assert_eq!(c18_t1_w.test_number, 1);
    assert_eq!(c18_t1_w.total_questions, 1);
    assert_eq!(c18_t1_w.sections.len(), 1);
    assert_eq!(c18_t1_w.sections[0].code, "C18_T1_W_T1");

    let other_writing_suites_with_two_sections = dataset
        .suites
        .iter()
        .filter(|s| s.domain == Domain::Writing && s.test_key != "C18_T1_W")
        .filter(|s| s.sections.len() == 2)
        .count();
    assert_eq!(other_writing_suites_with_two_sections, 15);
}

#[test]
fn verifies_c18_t3_r_p3_g1_data_incomplete_edge_case() {
    let dataset = load_dataset_from_path(dataset_path()).expect("dataset should load");

    let c18_t3_r = dataset
        .find_suite("C18_T3_R")
        .expect("C18_T3_R suite must exist");
    let group = c18_t3_r
        .sections
        .iter()
        .flat_map(|section| section.groups.iter())
        .find(|group| group.group_id == "C18_T3_R_P3_G1")
        .expect("C18_T3_R_P3_G1 group must exist");

    assert_eq!(group.widget_type, WidgetType::McqSingleRadio);
    assert_eq!(group.items.len(), 4);

    let row_indices: Vec<u32> = group.items.iter().map(|item| item.row_index).collect();
    assert_eq!(row_indices, vec![333, 334, 335, 336]);

    let question_numbers: Vec<Vec<u16>> = group
        .items
        .iter()
        .map(|item| item.question_numbers.clone())
        .collect();
    assert_eq!(question_numbers, vec![vec![27], vec![28], vec![29], vec![30]]);

    for item in &group.items {
        assert_eq!(item.data_incomplete, Some(true));
        let warning = item
            .warning_message
            .as_deref()
            .expect("dataIncomplete items must carry a warningMessage");
        assert!(!warning.trim().is_empty());
    }

    assert_eq!(DATA_INCOMPLETE_FALLBACK_OPTIONS, ["A", "B", "C", "D"]);

    let total_incomplete_items = dataset
        .suites
        .iter()
        .flat_map(|suite| suite.sections.iter())
        .flat_map(|section| section.groups.iter())
        .flat_map(|group| group.items.iter())
        .filter(|item| item.data_incomplete == Some(true))
        .count();
    assert_eq!(total_incomplete_items, 4);
}

#[test]
fn handles_parse_bytes_and_error_cases() {
    let bytes = std::fs::read(dataset_path()).expect("dataset file should be readable");
    let parsed = parse_dataset_bytes(&bytes)
        .expect("byte parser should deserialize dataset")
        .with_sorted_suites(BookSortOrder::Ascending);
    assert_eq!(parsed.suites.len(), 48);

    let parse_err = parse_dataset_str("{ invalid json }").expect_err("malformed JSON must fail");
    assert!(matches!(parse_err, DatasetError::Parse(_)));

    let io_err = load_dataset_from_path("nonexistent/path/question-bank.json")
        .expect_err("missing file must return Io error");
    assert!(matches!(io_err, DatasetError::Io { .. }));
}

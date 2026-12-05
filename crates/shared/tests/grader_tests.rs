use std::collections::BTreeMap;
use std::path::PathBuf;

use shared::{
    academic_reading_raw_score_to_band, grade_item, grade_mcq_pair, grade_multi_blank, grade_suite,
    is_answer_correct, is_answer_correct_with_options, listening_raw_score_to_band,
    load_dataset_from_path, normalize_answer, parse_blank_indices, raw_score_to_band,
    raw_score_to_band_for_domain, Domain, Group, Item, OptionItem, WidgetType,
    DEFAULT_DATASET_RELATIVE_PATH,
};

fn dataset_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(DEFAULT_DATASET_RELATIVE_PATH)
}

#[test]
fn normalizes_whitespace_case_and_trailing_punctuation() {
    assert_eq!(normalize_answer("  Sixty-Nine  "), "sixty-nine");
    assert_eq!(
        normalize_answer("  a\tGOOD   level of fitness. "),
        "a good level of fitness"
    );
    assert_eq!(normalize_answer("4.95"), "4.95");
    assert_eq!(normalize_answer("   \n\t  "), "");

    let variants = vec![
        "harbour".to_string(),
        "harbor".to_string(),
        "the harbour".to_string(),
        "the harbor".to_string(),
    ];
    assert!(is_answer_correct("  THE   Harbor. ", &variants));
    assert!(is_answer_correct("HARBOUR", &variants));
    assert!(!is_answer_correct("", &variants));
    assert!(!is_answer_correct("   ", &variants));
    assert!(!is_answer_correct("port", &variants));
}

#[test]
fn resolves_option_keys_and_labels_for_segmented_and_choice_widgets() {
    let tfng_options = vec![
        OptionItem {
            key: "A".to_string(),
            label: "TRUE".to_string(),
        },
        OptionItem {
            key: "B".to_string(),
            label: "FALSE".to_string(),
        },
        OptionItem {
            key: "C".to_string(),
            label: "NOT GIVEN".to_string(),
        },
    ];

    let accepted = vec!["B".to_string()];
    assert!(is_answer_correct_with_options(
        "b",
        &accepted,
        Some(&tfng_options)
    ));
    assert!(is_answer_correct_with_options(
        "  false  ",
        &accepted,
        Some(&tfng_options)
    ));
    assert!(!is_answer_correct_with_options(
        "TRUE",
        &accepted,
        Some(&tfng_options)
    ));
    assert!(!is_answer_correct_with_options(
        "NOT GIVEN",
        &accepted,
        Some(&tfng_options)
    ));
}

#[test]
fn parses_and_grades_multi_blank_items() {
    let template = "Bus {{BLANK:0}} stops near the {{BLANK:1}} and costs £{{BLANK:2}}.";
    assert_eq!(parse_blank_indices(template), vec![0, 1, 2]);

    let accepted = vec![
        vec![
            "69".to_string(),
            "sixty-nine".to_string(),
            "sixty nine".to_string(),
        ],
        vec!["stream".to_string()],
        vec!["4.95".to_string()],
    ];

    let all_correct = grade_multi_blank(
        &[
            "  Sixty Nine ".to_string(),
            "STREAM".to_string(),
            "4.95".to_string(),
        ],
        &accepted,
        None,
    );
    assert_eq!(all_correct, vec![true, true, true]);

    let partial_and_missing = grade_multi_blank(
        &["69".to_string(), "river".to_string()],
        &accepted,
        None,
    );
    assert_eq!(partial_and_missing, vec![true, false, false]);
}

#[test]
fn grades_mcq_pair_checkbox_regardless_of_order_and_blocks_duplicates_or_overselection() {
    let options = vec![
        OptionItem {
            key: "A".to_string(),
            label: "It has suitable geographical features.".to_string(),
        },
        OptionItem {
            key: "B".to_string(),
            label: "There is easy access to local facilities.".to_string(),
        },
        OptionItem {
            key: "C".to_string(),
            label: "It has good connections with the airport.".to_string(),
        },
        OptionItem {
            key: "D".to_string(),
            label: "The land is of little agricultural value.".to_string(),
        },
        OptionItem {
            key: "E".to_string(),
            label: "It will be convenient for workers.".to_string(),
        },
    ];
    let accepted_pair = vec![
        "There is easy access to local facilities".to_string(),
        "It will be convenient for workers".to_string(),
    ];

    // Reversed letter order scores 2/2.
    let reversed_letters = grade_mcq_pair(
        &["e".to_string(), "B".to_string()],
        &accepted_pair,
        Some(&options),
    );
    assert_eq!(reversed_letters.matched_count, 2);
    assert_eq!(reversed_letters.max_score, 2);
    assert!(reversed_letters.is_fully_correct);
    assert_eq!(reversed_letters.per_question_correct, vec![true, true]);

    // Full labels in reversed order also score 2/2.
    let reversed_labels = grade_mcq_pair(
        &[
            "It will be convenient for workers.".to_string(),
            "There is easy access to local facilities.".to_string(),
        ],
        &accepted_pair,
        Some(&options),
    );
    assert_eq!(reversed_labels.matched_count, 2);
    assert!(reversed_labels.is_fully_correct);

    // Partial match scores 1/2.
    let partial = grade_mcq_pair(
        &["A".to_string(), "E".to_string()],
        &accepted_pair,
        Some(&options),
    );
    assert_eq!(partial.matched_count, 1);
    assert!(!partial.is_fully_correct);
    assert_eq!(partial.per_question_correct, vec![true, false]);

    // Duplicate selection (same letter or letter + its own label) scores at most 1/2.
    let dup_letters = grade_mcq_pair(
        &["B".to_string(), "b".to_string()],
        &accepted_pair,
        Some(&options),
    );
    assert_eq!(dup_letters.matched_count, 1);
    assert!(!dup_letters.is_fully_correct);

    let dup_key_and_label = grade_mcq_pair(
        &[
            "B".to_string(),
            "There is easy access to local facilities.".to_string(),
        ],
        &accepted_pair,
        Some(&options),
    );
    assert_eq!(dup_key_and_label.matched_count, 1);

    // Selecting more than 2 distinct options invalidates the pair (0/2).
    let overselected = grade_mcq_pair(
        &["A".to_string(), "B".to_string(), "E".to_string()],
        &accepted_pair,
        Some(&options),
    );
    assert_eq!(overselected.matched_count, 0);
    assert!(!overselected.is_fully_correct);
    assert_eq!(overselected.per_question_correct, vec![false, false]);
}

#[test]
fn verifies_separate_listening_and_academic_reading_band_tables_from_0_to_40() {
    let listening_expected: &[(u16, f32)] = &[
        (0, 0.0),
        (1, 1.5),
        (2, 2.0),
        (3, 2.0),
        (4, 2.5),
        (5, 2.5),
        (6, 3.0),
        (7, 3.0),
        (8, 3.5),
        (9, 3.5),
        (10, 4.0),
        (12, 4.0),
        (13, 4.5),
        (15, 4.5),
        (16, 5.0),
        (17, 5.0),
        (18, 5.5),
        (22, 5.5),
        (23, 6.0),
        (25, 6.0),
        (26, 6.5),
        (29, 6.5),
        (30, 7.0),
        (31, 7.0),
        (32, 7.5),
        (34, 7.5),
        (35, 8.0),
        (36, 8.0),
        (37, 8.5),
        (38, 8.5),
        (39, 9.0),
        (40, 9.0),
        (45, 9.0),
    ];
    for &(raw, expected_band) in listening_expected {
        assert_eq!(
            listening_raw_score_to_band(raw),
            expected_band,
            "Listening raw score {raw}"
        );
        assert_eq!(
            raw_score_to_band_for_domain(Domain::Listening, raw),
            Some(expected_band)
        );
    }

    let reading_expected: &[(u16, f32)] = &[
        (0, 0.0),
        (1, 1.5),
        (2, 2.0),
        (3, 2.0),
        (4, 2.5),
        (5, 2.5),
        (6, 3.0),
        (7, 3.0),
        (8, 3.5),
        (9, 3.5),
        (10, 4.0),
        (12, 4.0),
        (13, 4.5),
        (14, 4.5),
        (15, 5.0),
        (18, 5.0),
        (19, 5.5),
        (22, 5.5),
        (23, 6.0),
        (26, 6.0),
        (27, 6.5),
        (29, 6.5),
        (30, 7.0),
        (32, 7.0),
        (33, 7.5),
        (34, 7.5),
        (35, 8.0),
        (36, 8.0),
        (37, 8.5),
        (38, 8.5),
        (39, 9.0),
        (40, 9.0),
        (50, 9.0),
    ];
    for &(raw, expected_band) in reading_expected {
        assert_eq!(
            academic_reading_raw_score_to_band(raw),
            expected_band,
            "Academic Reading raw score {raw}"
        );
        assert_eq!(raw_score_to_band(raw), expected_band);
        assert_eq!(
            raw_score_to_band_for_domain(Domain::Reading, raw),
            Some(expected_band)
        );
    }

    // Explicit thresholds where Listening and Academic Reading differ.
    assert_eq!(listening_raw_score_to_band(32), 7.5);
    assert_eq!(academic_reading_raw_score_to_band(32), 7.0);
    assert_eq!(listening_raw_score_to_band(26), 6.5);
    assert_eq!(academic_reading_raw_score_to_band(26), 6.0);
    assert_eq!(listening_raw_score_to_band(18), 5.5);
    assert_eq!(academic_reading_raw_score_to_band(18), 5.0);
    assert_eq!(listening_raw_score_to_band(15), 4.5);
    assert_eq!(academic_reading_raw_score_to_band(15), 5.0);

    // Monotonicity and 0.5-step invariant across 0..=40.
    for raw in 0..40 {
        let l_curr = listening_raw_score_to_band(raw);
        let l_next = listening_raw_score_to_band(raw + 1);
        assert!(l_curr <= l_next);
        assert_eq!((l_curr * 2.0).fract(), 0.0);

        let r_curr = academic_reading_raw_score_to_band(raw);
        let r_next = academic_reading_raw_score_to_band(raw + 1);
        assert!(r_curr <= r_next);
        assert_eq!((r_curr * 2.0).fract(), 0.0);
    }

    assert_eq!(raw_score_to_band_for_domain(Domain::Writing, 2), None);
}

#[test]
fn grades_all_32_objective_suites_in_real_dataset_to_40_out_of_40() {
    let dataset = load_dataset_from_path(dataset_path()).expect("dataset should load");

    for suite in &dataset.suites {
        if suite.domain == Domain::Writing {
            let writing_grade = grade_suite(suite, &BTreeMap::new());
            assert_eq!(writing_grade.raw_score, 0);
            assert_eq!(writing_grade.total_questions, 0);
            assert_eq!(writing_grade.band_score, None);
            continue;
        }

        // 1. Submit exact accepted answers (with reversed pair order for MCQ_PAIR_CHECKBOX).
        let mut text_answers: BTreeMap<u16, Vec<String>> = BTreeMap::new();
        // 2. Submit option keys ("A", "B", ...) wherever options are defined.
        let mut key_answers: BTreeMap<u16, Vec<String>> = BTreeMap::new();

        for section in &suite.sections {
            for group in &section.groups {
                for item in &group.items {
                    let options = item
                        .mcq_options
                        .as_deref()
                        .or(group.shared_options.as_deref());

                    if group.widget_type == WidgetType::McqPairCheckbox {
                        let pair = &item.accepted_answers[0];
                        let reversed_pair: Vec<String> = pair.iter().rev().cloned().collect();
                        text_answers.insert(item.question_numbers[0], reversed_pair);

                        // Also test split submission across [q1, q2] using option keys.
                        if let Some(opts) = options {
                            let matched_keys: Vec<String> = pair
                                .iter()
                                .rev()
                                .map(|ans| {
                                    opts.iter()
                                        .find(|opt| {
                                            is_answer_correct_with_options(
                                                &opt.key,
                                                std::slice::from_ref(ans),
                                                Some(opts),
                                            )
                                        })
                                        .map(|opt| opt.key.clone())
                                        .unwrap_or_else(|| ans.clone())
                                })
                                .collect();
                            for (q, k) in item.question_numbers.iter().zip(matched_keys) {
                                key_answers.insert(*q, vec![k]);
                            }
                        }
                    } else {
                        for (idx, &q_num) in item.question_numbers.iter().enumerate() {
                            let variants = &item.accepted_answers[idx];
                            // Pick the last variant in uppercase to exercise alternates.
                            let chosen_text = variants
                                .last()
                                .expect("objective item must have at least 1 accepted answer")
                                .to_uppercase();
                            text_answers.insert(q_num, vec![chosen_text.clone()]);

                            let chosen_key = options
                                .and_then(|opts| {
                                    opts.iter()
                                        .find(|opt| {
                                            is_answer_correct_with_options(
                                                &opt.key,
                                                variants,
                                                Some(opts),
                                            )
                                        })
                                        .map(|opt| opt.key.clone())
                                })
                                .unwrap_or(chosen_text);
                            key_answers.insert(q_num, vec![chosen_key]);
                        }
                    }
                }
            }
        }

        let text_grade = grade_suite(suite, &text_answers);
        assert_eq!(
            text_grade.total_questions, 40,
            "{} should have 40 objective questions",
            suite.test_key
        );
        assert_eq!(
            text_grade.raw_score, 40,
            "{} text answers should score 40/40",
            suite.test_key
        );
        assert_eq!(text_grade.band_score, Some(9.0));

        let key_grade = grade_suite(suite, &key_answers);
        assert_eq!(
            key_grade.raw_score, 40,
            "{} option-key answers should score 40/40",
            suite.test_key
        );
        assert_eq!(key_grade.band_score, Some(9.0));

        let empty_grade = grade_suite(suite, &BTreeMap::new());
        assert_eq!(empty_grade.raw_score, 0);
        assert_eq!(empty_grade.band_score, Some(0.0));
    }
}

#[test]
fn grades_data_incomplete_item_with_fallback_letters() {
    let group = Group {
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
        items: Vec::new(),
    };
    let item = Item {
        row_index: 333,
        question_numbers: vec![27],
        prompt_template: "Question 27".to_string(),
        accepted_answers: vec![vec!["C".to_string()]],
        mcq_options: None,
        raw_correct_answer: "C".to_string(),
        data_incomplete: Some(true),
        warning_message: Some("Options A-D unavailable in source CSV.".to_string()),
    };

    let correct = grade_item(&group, &item, &[" c ".to_string()]);
    assert_eq!(correct.correct_count, 1);
    assert_eq!(correct.max_score, 1);

    let wrong = grade_item(&group, &item, &["A".to_string()]);
    assert_eq!(wrong.correct_count, 0);
    assert_eq!(wrong.max_score, 1);
}

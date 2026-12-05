use dioxus::prelude::*;
use shared::{
    academic_reading_raw_score_to_band, is_answer_correct, listening_raw_score_to_band,
    AttemptResult, Domain, MascotState, QuestionGrade,
};

use crate::components::widgets::AnswerMap;
use crate::components::{
    BandBadge, BandBadgeVariant, ButtonVariant, Card, CardVariant, FeedbackBanner, FeedbackKind,
    MascotView, ProgressBar, ProgressVariant, TactileButton,
};

/// Filter tabs for scanning the per-question IELTS review list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReviewFilter {
    All,
    Incorrect,
    Correct,
}

/// Complete objective mock test result rendered by [`ResultScreen`].
#[derive(Debug, Clone, PartialEq)]
pub struct MockResultSummary {
    pub test_key: String,
    pub domain: Domain,
    pub correct_count: u16,
    pub total_questions: u16,
    pub band_score: f32,
    pub review: Vec<QuestionGrade>,
}

impl From<&AttemptResult> for MockResultSummary {
    fn from(result: &AttemptResult) -> Self {
        Self {
            test_key: result.test_key.clone(),
            domain: result.domain,
            correct_count: result.correct_count,
            total_questions: result.total_questions,
            band_score: result.band_score,
            review: result.review.clone(),
        }
    }
}

/// Selects Boreas's emotional state for the result header per `icon/GSM.md` & `F13`:
/// - `SupportiveThinking` when actively filtering/reviewing mistakes or below Band 7.0
/// - `Celebration` when celebrating strong scores (`>= 7.0`, with Amber Gold badge at `>= 8.0`)
pub fn result_mascot_state(
    band_score: f32,
    filter: ReviewFilter,
    incorrect_count: usize,
) -> MascotState {
    if filter == ReviewFilter::Incorrect && incorrect_count > 0 {
        return MascotState::SupportiveThinking;
    }
    if band_score >= 7.0 {
        MascotState::Celebration
    } else {
        MascotState::SupportiveThinking
    }
}

/// Builds a realistic 40-question graded review summary from submitted `answers`
/// until `F21` wires live `POST /api/v1/attempts/:id/submit` responses.
pub fn build_preview_result(
    test_key: &str,
    domain: Domain,
    answers: &AnswerMap,
) -> MockResultSummary {
    let reference_keys: [&[&str]; 40] = [
        &["69", "sixty-nine", "sixty nine"],
        &["stream"],
        &["data"],
        &["map"],
        &["visitors"],
        &["sounds"],
        &["freedom"],
        &["skills"],
        &["4.95"],
        &["leaders"],
        &["B"],
        &["A"],
        &["B"],
        &["C"],
        &["A"],
        &["G"],
        &["C"],
        &["B"],
        &["D"],
        &["A"],
        &["B", "D"],
        &["B", "D"],
        &["A", "E"],
        &["A", "E"],
        &["D"],
        &["B"],
        &["C"],
        &["A"],
        &["D"],
        &["B"],
        &["walls"],
        &["son"],
        &["fuel"],
        &["oxygen"],
        &["rectangular"],
        &["lamps"],
        &["family"],
        &["winter"],
        &["soil"],
        &["rain"],
    ];

    let has_user_input = !answers.is_empty();
    let mut review = Vec::with_capacity(40);
    let mut correct_count = 0u16;

    for (idx, variants) in reference_keys.iter().enumerate() {
        let q_num = (idx + 1) as u16;
        let accepted_answers: Vec<String> = variants.iter().map(|v| (*v).to_string()).collect();

        let (user_answer, is_correct) = if has_user_input {
            let submitted = answers
                .get(&q_num)
                .map(|vals| vals.join(", "))
                .unwrap_or_default();
            let ok = is_answer_correct(&submitted, &accepted_answers);
            (submitted, ok)
        } else {
            // Showcase a realistic Band 8.0 (36/40) mock test when previewed without prior input.
            let is_miss = matches!(q_num, 9 | 15 | 27 | 35);
            if is_miss {
                ("sample attempt".to_string(), false)
            } else {
                (accepted_answers[0].clone(), true)
            }
        };

        if is_correct {
            correct_count += 1;
        }

        review.push(QuestionGrade {
            question_number: q_num,
            user_answer,
            accepted_answers,
            is_correct,
        });
    }

    let band_score = match domain {
        Domain::Listening => listening_raw_score_to_band(correct_count),
        Domain::Reading | Domain::Writing => academic_reading_raw_score_to_band(correct_count),
    };

    MockResultSummary {
        test_key: test_key.to_string(),
        domain,
        correct_count,
        total_questions: 40,
        band_score,
        review,
    }
}

/// Filters review rows by [`ReviewFilter`].
pub fn filter_review_rows(rows: &[QuestionGrade], filter: ReviewFilter) -> Vec<QuestionGrade> {
    rows.iter()
        .filter(|row| match filter {
            ReviewFilter::All => true,
            ReviewFilter::Incorrect => !row.is_correct,
            ReviewFilter::Correct => row.is_correct,
        })
        .cloned()
        .collect()
}

/// Mock Test Result Celebration & Per-Question Answer Review screen (`06`).
#[component]
pub fn ResultScreen(
    test_key: String,
    domain: Domain,
    #[props(optional)] submitted_answers: Option<AnswerMap>,
    #[props(optional)] result_override: Option<MockResultSummary>,
    on_retry: EventHandler<()>,
    on_back_home: EventHandler<()>,
) -> Element {
    let summary = result_override.unwrap_or_else(|| {
        let map = submitted_answers.unwrap_or_default();
        build_preview_result(&test_key, domain, &map)
    });

    let mut active_filter = use_signal(|| ReviewFilter::All);
    let mut expanded_question = use_signal(|| {
        summary
            .review
            .iter()
            .find(|r| !r.is_correct)
            .map(|r| r.question_number)
    });

    let incorrect_count = summary.review.iter().filter(|r| !r.is_correct).count();
    let correct_total = summary.correct_count;
    let total_q = summary.total_questions.max(1);
    let band = summary.band_score;
    let is_high_band = band >= 8.0;
    let accuracy_pct = (f32::from(correct_total) / f32::from(total_q) * 100.0).clamp(0.0, 100.0);

    let filter = active_filter();
    let mascot_state = result_mascot_state(band, filter, incorrect_count);
    let visible_rows = filter_review_rows(&summary.review, filter);

    let hero_headline = if is_high_band {
        "Outstanding Band Score!"
    } else if band >= 7.0 {
        "Strong Mock Performance!"
    } else {
        "Solid Practice — Let's Review!"
    };
    let hero_caption = if mascot_state == MascotState::SupportiveThinking {
        "Every mistake is a shortcut to a higher band. Inspect each answer below."
    } else {
        "Boreas is proud of your consistency — review your answers to lock in Band 8.0+."
    };

    rsx! {
        section { class: "practice-screen result-screen",
            header { class: "practice-header__top",
                button {
                    r#type: "button",
                    class: "icon-back-btn",
                    aria_label: "Back to Home",
                    onclick: move |_| on_back_home.call(()),
                    svg {
                        width: "20",
                        height: "20",
                        view_box: "0 0 24 24",
                        fill: "none",
                        stroke: "currentColor",
                        stroke_width: "2.4",
                        stroke_linecap: "round",
                        stroke_linejoin: "round",
                        "aria-hidden": "true",
                        path { d: "M15 18l-6-6 6-6" }
                    }
                    span { "Home" }
                }
                span { class: "practice-suite-pill tabular-nums", "{summary.test_key}" }
            }

            Card {
                variant: if is_high_band {
                    CardVariant::Navy
                } else {
                    CardVariant::Tinted
                },
                div { class: "result-hero",
                    MascotView {
                        state: mascot_state,
                        size: 96,
                        show_halo: true,
                    }
                    div { class: "result-hero__copy",
                        BandBadge {
                            band,
                            label: if is_high_band {
                                Some("High Score · Band".to_string())
                            } else {
                                Some("Band".to_string())
                            },
                            variant: BandBadgeVariant::for_band(band),
                        }
                        h2 {
                            class: if is_high_band {
                                "result-hero__title result-hero__title--light"
                            } else {
                                "result-hero__title"
                            },
                            "{hero_headline}"
                        }
                        p {
                            class: if is_high_band {
                                "result-hero__score result-hero__score--light tabular-nums"
                            } else {
                                "result-hero__score tabular-nums"
                            },
                            "{correct_total} / {total_q} Correct ({accuracy_pct:.0}%)"
                        }
                    }
                }
                div { class: "result-hero__bar",
                    ProgressBar {
                        value: accuracy_pct,
                        variant: if is_high_band {
                            ProgressVariant::AmberHighBand
                        } else {
                            ProgressVariant::Glacier
                        },
                    }
                }
            }

            FeedbackBanner {
                kind: if mascot_state == MascotState::Celebration {
                    FeedbackKind::Correct
                } else {
                    FeedbackKind::Supportive
                },
                title: if mascot_state == MascotState::SupportiveThinking {
                    "Supportive Review Mode".to_string()
                } else {
                    "Mock Test Graded".to_string()
                },
                message: hero_caption.to_string(),
            }

            div {
                class: "review-filter-bar",
                role: "tablist",
                aria_label: "Filter answer review",
                for (tab, label) in [
                    (ReviewFilter::All, format!("All ({})", summary.review.len())),
                    (ReviewFilter::Incorrect, format!("To Review ({incorrect_count})")),
                    (ReviewFilter::Correct, format!("Correct ({correct_total})")),
                ] {
                    {
                        let active = filter == tab;
                        rsx! {
                            button {
                                key: "{label}",
                                r#type: "button",
                                role: "tab",
                                aria_selected: if active { "true" } else { "false" },
                                class: if active {
                                    "reading-mode-btn reading-mode-btn--active tabular-nums"
                                } else {
                                    "reading-mode-btn tabular-nums"
                                },
                                onclick: move |_| active_filter.set(tab),
                                "{label}"
                            }
                        }
                    }
                }
            }

            div { class: "review-list",
                for row in visible_rows {
                    {
                        let q_num = row.question_number;
                        let is_expanded = expanded_question() == Some(q_num);
                        let user_display = if row.user_answer.trim().is_empty() {
                            "No answer".to_string()
                        } else {
                            row.user_answer.clone()
                        };
                        let accepted_display = row.accepted_answers.join(" / ");
                        let row_class = if row.is_correct {
                            "review-card review-card--correct"
                        } else {
                            "review-card review-card--review"
                        };

                        rsx! {
                            div { key: "rev-{q_num}", class: "{row_class}",
                                button {
                                    r#type: "button",
                                    class: "review-card__toggle",
                                    aria_expanded: if is_expanded { "true" } else { "false" },
                                    onclick: move |_| {
                                        if expanded_question() == Some(q_num) {
                                            expanded_question.set(None);
                                        } else {
                                            expanded_question.set(Some(q_num));
                                        }
                                    },
                                    span { class: "q-pill tabular-nums", "Q{q_num}" }
                                    span { class: "review-card__summary", "{user_display}" }
                                    span {
                                        class: if row.is_correct {
                                            "review-status-pill review-status-pill--ok"
                                        } else {
                                            "review-status-pill review-status-pill--miss"
                                        },
                                        if row.is_correct { "Correct" } else { "Review" }
                                    }
                                }

                                if is_expanded {
                                    div { class: "review-card__details",
                                        div { class: "review-detail-row",
                                            span { class: "review-detail__label", "Your answer" }
                                            span { class: "review-detail__val", "{user_display}" }
                                        }
                                        div { class: "review-detail-row",
                                            span { class: "review-detail__label", "Accepted answer" }
                                            span { class: "review-detail__val review-detail__val--key",
                                                "{accepted_display}"
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            footer { class: "practice-footer__nav",
                TactileButton {
                    variant: ButtonVariant::Secondary,
                    onclick: move |_| on_retry.call(()),
                    "Practice Again"
                }
                TactileButton {
                    variant: ButtonVariant::AmberCta,
                    onclick: move |_| on_back_home.call(()),
                    "Back to Catalog"
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switches_mascot_between_celebration_and_supportive_thinking() {
        assert_eq!(
            result_mascot_state(8.0, ReviewFilter::All, 4),
            MascotState::Celebration
        );
        assert_eq!(
            result_mascot_state(8.0, ReviewFilter::Incorrect, 4),
            MascotState::SupportiveThinking
        );
        assert_eq!(
            result_mascot_state(6.0, ReviewFilter::All, 15),
            MascotState::SupportiveThinking
        );
    }

    #[test]
    fn builds_preview_result_and_filters_review_rows_accurately() {
        let default_preview = build_preview_result("C19_T1_L", Domain::Listening, &AnswerMap::new());
        assert_eq!(default_preview.correct_count, 36);
        assert_eq!(default_preview.total_questions, 40);
        assert_eq!(default_preview.band_score, 8.0);
        assert_eq!(
            BandBadgeVariant::for_band(default_preview.band_score),
            BandBadgeVariant::HighScore
        );

        let incorrect = filter_review_rows(&default_preview.review, ReviewFilter::Incorrect);
        let correct = filter_review_rows(&default_preview.review, ReviewFilter::Correct);
        assert_eq!(incorrect.len(), 4);
        assert_eq!(correct.len(), 36);

        let mut partial = AnswerMap::new();
        partial.insert(1, vec!["sixty-nine".to_string()]);
        partial.insert(2, vec!["stream".to_string()]);
        let graded = build_preview_result("C19_T1_L", Domain::Listening, &partial);
        assert_eq!(graded.correct_count, 2);
        assert_eq!(graded.band_score, listening_raw_score_to_band(2));
    }
}

use dioxus::prelude::*;
use shared::{Domain, PublicSection, PublicSuite, SharedOptionDisplayMode, WidgetType};

use crate::components::widgets::{
    AnswerChange, AnswerMap, QuestionGroupRenderer, WidgetGroup, WidgetItem, WidgetOption,
};
use crate::components::{ButtonVariant, ProgressBar, ProgressVariant, TactileButton};

/// Minimum and maximum font size (px) for the `Source Serif 4` editorial passage reader.
pub const MIN_READER_FONT_PX: u16 = 15;
pub const DEFAULT_READER_FONT_PX: u16 = 17;
pub const MAX_READER_FONT_PX: u16 = 21;

/// Display mode for balancing Reading passage copy and IELTS question groups on mobile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadingViewMode {
    Passage,
    Questions,
    Split,
}

/// `PartialEq`-enabled view model for one IELTS Academic Reading passage (Passage 1–3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadingPassageView {
    pub code: String,
    pub passage_number: u16,
    pub topic_label: String,
    pub title: String,
    pub passage_text: String,
    pub question_start: u16,
    pub question_end: u16,
    pub total_questions: u16,
    pub groups: Vec<WidgetGroup>,
}

impl From<&PublicSection> for ReadingPassageView {
    fn from(section: &PublicSection) -> Self {
        Self {
            code: section.code.clone(),
            passage_number: section.part_or_passage_number,
            topic_label: section.topic_label.clone(),
            title: section.title.clone(),
            passage_text: section.passage_text.clone(),
            question_start: section.question_start,
            question_end: section.question_end,
            total_questions: section.total_questions,
            groups: section.groups.iter().map(WidgetGroup::from).collect(),
        }
    }
}

/// Extracts Reading passage view models from a loaded [`PublicSuite`].
#[allow(dead_code)]
pub fn reading_passages_from_suite(suite: &PublicSuite) -> Vec<ReadingPassageView> {
    suite
        .sections
        .iter()
        .map(ReadingPassageView::from)
        .collect()
}

/// Clamps editorial passage font size into `15..=21` px.
pub const fn clamp_reader_font_size(px: u16) -> u16 {
    if px < MIN_READER_FONT_PX {
        MIN_READER_FONT_PX
    } else if px > MAX_READER_FONT_PX {
        MAX_READER_FONT_PX
    } else {
        px
    }
}

/// Splits raw `passageText` into clean non-empty paragraphs for editorial rendering.
pub fn split_passage_paragraphs(passage_text: &str) -> Vec<String> {
    passage_text
        .split('\n')
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(ToString::to_string)
        .collect()
}

/// Finds which passage index (`0..3`) owns `question_number` (`1..=40`).
pub fn passage_index_for_question(
    passages: &[ReadingPassageView],
    question_number: u16,
) -> Option<usize> {
    passages
        .iter()
        .position(|p| question_number >= p.question_start && question_number <= p.question_end)
}

/// Returns `true` when `question_number` has a non-empty user response.
pub fn is_question_answered(
    answers: &AnswerMap,
    passages: &[ReadingPassageView],
    question_number: u16,
) -> bool {
    if answers
        .get(&question_number)
        .and_then(|vals| vals.first())
        .map(|v| !v.trim().is_empty())
        .unwrap_or(false)
    {
        return true;
    }

    // Handle `MCQ_PAIR_CHECKBOX` where both selections are stored under the pair's first question.
    for passage in passages {
        for group in &passage.groups {
            if group.widget_type != WidgetType::McqPairCheckbox {
                continue;
            }
            for item in &group.items {
                if let Some(pos) = item
                    .question_numbers
                    .iter()
                    .position(|&q| q == question_number)
                {
                    let mut filled = 0usize;
                    for &q in &item.question_numbers {
                        if let Some(vals) = answers.get(&q) {
                            filled += vals.iter().filter(|v| !v.trim().is_empty()).count();
                        }
                    }
                    return pos < filled;
                }
            }
        }
    }

    false
}

/// Counts answered questions inside a single Reading passage.
pub fn passage_answered_count(
    answers: &AnswerMap,
    passages: &[ReadingPassageView],
    passage: &ReadingPassageView,
) -> usize {
    (passage.question_start..=passage.question_end)
        .filter(|&q| is_question_answered(answers, passages, q))
        .count()
}

/// Builds a realistic 3-passage, 40-question offline Reading preview for `test_key`.
///
/// For `C18_T3_R`, explicitly models the documented `C18_T3_R_P3_G1` `dataIncomplete`
/// edge case (Q27–30) so the warning banner and fallback `A–D` controls can be exercised.
pub fn fallback_reading_passages(test_key: &str) -> Vec<ReadingPassageView> {
    let is_c18_t3 = test_key == "C18_T3_R";

    let p1 = ReadingPassageView {
        code: format!("{test_key}_P1"),
        passage_number: 1,
        topic_label: "Passage 1".to_string(),
        title: "How Tennis Rackets Have Changed".to_string(),
        passage_text: concat!(
            "In 2016, the British professional tennis player Andy Murray was ranked as the world's ",
            "number one. It was an incredible achievement by any standard, made even more remarkable ",
            "by the fact that he did this during a period considered to be one of the strongest in ",
            "the sport's history.\n\n",
            "A key factor in modern tennis has been the continuous evolution of racket materials ",
            "and string technology. Wooden frames gradually gave way to aluminium, fibreglass, and ",
            "graphite composites, allowing players to generate far greater topspin without sacrificing ",
            "control.\n\n",
            "Specialists also began customising balance points by adding tiny lead weights under the ",
            "frame bumper and adjusting grip thickness to match each athlete's swing mechanics."
        )
        .to_string(),
        question_start: 1,
        question_end: 13,
        total_questions: 13,
        groups: vec![
            WidgetGroup {
                group_id: format!("{test_key}_P1_G1"),
                domain: Domain::Reading,
                question_start: 1,
                question_end: 7,
                widget_type: WidgetType::TfngSegmented,
                group_title: Some("Statements about Modern Tennis".to_string()),
                instruction_text:
                    "Do the following statements agree with the information given in Passage 1?"
                        .to_string(),
                image_url: None,
                shared_options: Vec::new(),
                shared_option_display_mode: None,
                items: (1..=7)
                    .map(|q| WidgetItem {
                        row_index: u32::from(q),
                        question_numbers: vec![q],
                        prompt_template: format!(
                            "Statement {q}: Equipment engineering played a measurable role in modern tennis performance."
                        ),
                        mcq_options: None,
                        data_incomplete: false,
                        warning_message: None,
                    })
                    .collect(),
            },
            WidgetGroup {
                group_id: format!("{test_key}_P1_G2"),
                domain: Domain::Reading,
                question_start: 8,
                question_end: 13,
                widget_type: WidgetType::FillInInlineText,
                group_title: Some("Racket Customisation Notes".to_string()),
                instruction_text: "Choose ONE WORD ONLY from the passage for each answer."
                    .to_string(),
                image_url: None,
                shared_options: Vec::new(),
                shared_option_display_mode: None,
                items: vec![WidgetItem {
                    row_index: 8,
                    question_numbers: (8..=13).collect(),
                    prompt_template: concat!(
                        "Frame coating: protective {{BLANK:0}} is often applied.\n",
                        "Spin control: modern strings boost {{BLANK:1}}.\n",
                        "Preparation: players adapt during daily {{BLANK:2}}.\n",
                        "Traditional strings: historically made from animal {{BLANK:3}}.\n",
                        "Balance adjustment: technicians add lead {{BLANK:4}}.\n",
                        "Handle comfort: players wrap customised {{BLANK:5}}."
                    )
                    .to_string(),
                    mcq_options: None,
                    data_incomplete: false,
                    warning_message: None,
                }],
            },
        ],
    };

    let heading_opts = vec![
        WidgetOption {
            key: "i".to_string(),
            label: "Early engineering challenges underground".to_string(),
        },
        WidgetOption {
            key: "ii".to_string(),
            label: "Economic impact on nearby settlements".to_string(),
        },
        WidgetOption {
            key: "iii".to_string(),
            label: "Evidence of long-distance trade links".to_string(),
        },
        WidgetOption {
            key: "iv".to_string(),
            label: "How water power transformed extraction".to_string(),
        },
    ];

    let p2 = ReadingPassageView {
        code: format!("{test_key}_P2"),
        passage_number: 2,
        topic_label: "Passage 2".to_string(),
        title: "The Pirates of the Ancient Mediterranean".to_string(),
        passage_text: concat!(
            "A. In the first and second millennia BCE, pirates sailed around the Mediterranean, ",
            "attacking ships and avoiding pursuers by slipping into rocky coastal coves.\n\n",
            "B. Because rocky terrain limited large-scale agriculture, coastal communities relied ",
            "heavily on seafaring skills, navigation knowledge, and seasonal maritime commerce.\n\n",
            "C. Surviving inscriptions and diplomatic treaties show that regional rulers alternated ",
            "between suppressing piracy with naval patrols and tolerating raiders when trade routes ",
            "shifted."
        )
        .to_string(),
        question_start: 14,
        question_end: 26,
        total_questions: 13,
        groups: vec![
            WidgetGroup {
                group_id: format!("{test_key}_P2_G1"),
                domain: Domain::Reading,
                question_start: 14,
                question_end: 23,
                widget_type: WidgetType::MatchingDropdown,
                group_title: Some("Matching Information".to_string()),
                instruction_text: "Choose the correct heading (i–iv) for each item.".to_string(),
                image_url: None,
                shared_options: heading_opts,
                shared_option_display_mode: Some(SharedOptionDisplayMode::Roman),
                items: (14..=23)
                    .map(|q| WidgetItem {
                        row_index: u32::from(q),
                        question_numbers: vec![q],
                        prompt_template: format!(
                            "Detail {q}: Reference to maritime geography or coastal governance."
                        ),
                        mcq_options: None,
                        data_incomplete: false,
                        warning_message: None,
                    })
                    .collect(),
            },
            WidgetGroup {
                group_id: format!("{test_key}_P2_G2"),
                domain: Domain::Reading,
                question_start: 24,
                question_end: 26,
                widget_type: WidgetType::ShortAnswerText,
                group_title: Some("Short-Answer Questions".to_string()),
                instruction_text: "Write NO MORE THAN TWO WORDS for each answer.".to_string(),
                image_url: None,
                shared_options: Vec::new(),
                shared_option_display_mode: None,
                items: (24..=26)
                    .map(|q| WidgetItem {
                        row_index: u32::from(q),
                        question_numbers: vec![q],
                        prompt_template: format!(
                            "Question {q}: Which coastal feature helped ancient sailors evade capture?"
                        ),
                        mcq_options: None,
                        data_incomplete: false,
                        warning_message: None,
                    })
                    .collect(),
            },
        ],
    };

    let p3_mcq_opts = vec![
        WidgetOption {
            key: "A".to_string(),
            label: "It highlights how context shapes interpretation.".to_string(),
        },
        WidgetOption {
            key: "B".to_string(),
            label: "It challenges earlier assumptions about memory.".to_string(),
        },
        WidgetOption {
            key: "C".to_string(),
            label: "It demonstrates the limits of automated grading.".to_string(),
        },
        WidgetOption {
            key: "D".to_string(),
            label: "It compares two contrasting classroom methods.".to_string(),
        },
    ];
    let word_bank_opts = vec![
        WidgetOption {
            key: "A".to_string(),
            label: "constant conflict".to_string(),
        },
        WidgetOption {
            key: "B".to_string(),
            label: "additional evidence".to_string(),
        },
        WidgetOption {
            key: "C".to_string(),
            label: "different locations".to_string(),
        },
        WidgetOption {
            key: "D".to_string(),
            label: "public trust".to_string(),
        },
        WidgetOption {
            key: "E".to_string(),
            label: "scientific consensus".to_string(),
        },
        WidgetOption {
            key: "F".to_string(),
            label: "early exposure".to_string(),
        },
    ];

    let p3 = ReadingPassageView {
        code: format!("{test_key}_P3"),
        passage_number: 3,
        topic_label: "Passage 3".to_string(),
        title: if is_c18_t3 {
            "The Case for Mixed-Ability Classrooms".to_string()
        } else {
            "The Persistence and Peril of Misinformation".to_string()
        },
        passage_text: concat!(
            "Researchers studying how readers evaluate complex claims have found that accuracy ",
            "depends not only on factual recall, but also on whether people pause to verify sources ",
            "before sharing them.\n\n",
            "When corrective campaigns explain the reasoning behind a misconception clearly, ",
            "audiences retain the updated explanation far longer than when they are given a brief ",
            "true-or-false label alone.\n\n",
            "Educators argue that cultivating critical reading habits early equips learners to ",
            "distinguish well-supported arguments from persuasive speculation."
        )
        .to_string(),
        question_start: 27,
        question_end: 40,
        total_questions: 14,
        groups: vec![
            WidgetGroup {
                group_id: format!("{test_key}_P3_G1"),
                domain: Domain::Reading,
                question_start: 27,
                question_end: 30,
                widget_type: WidgetType::McqSingleRadio,
                group_title: Some("Author's Purpose".to_string()),
                instruction_text: "Choose the correct letter, A, B, C or D.".to_string(),
                image_url: None,
                shared_options: Vec::new(),
                shared_option_display_mode: None,
                items: (27..=30)
                    .map(|q| WidgetItem {
                        row_index: u32::from(306 + q),
                        question_numbers: vec![q],
                        prompt_template: format!(
                            "Question {q}: Why does the writer introduce this classroom example?"
                        ),
                        mcq_options: if is_c18_t3 {
                            None
                        } else {
                            Some(p3_mcq_opts.clone())
                        },
                        data_incomplete: is_c18_t3,
                        warning_message: if is_c18_t3 {
                            Some(
                                "Teks opsi A–D tidak tersedia pada dataset CSV sumber (baris 333–336). Pilih huruf A–D sesuai lembar soal cetak."
                                    .to_string(),
                            )
                        } else {
                            None
                        },
                    })
                    .collect(),
            },
            WidgetGroup {
                group_id: format!("{test_key}_P3_G2"),
                domain: Domain::Reading,
                question_start: 31,
                question_end: 36,
                widget_type: WidgetType::FillInWordBankSelect,
                group_title: Some("Summary Completion".to_string()),
                instruction_text: "Complete the summary using the list of phrases, A–F, below."
                    .to_string(),
                image_url: None,
                shared_options: word_bank_opts,
                shared_option_display_mode: Some(SharedOptionDisplayMode::WordBank),
                items: vec![WidgetItem {
                    row_index: 31,
                    question_numbers: (31..=36).collect(),
                    prompt_template: concat!(
                        "Debates arise around {{BLANK:0}} when groups interpret new studies.\n",
                        "Reviewers frequently request {{BLANK:1}} from {{BLANK:2}} before ",
                        "forming {{BLANK:3}}.\n",
                        "Transparent reporting strengthens {{BLANK:4}}, especially alongside ",
                        "{{BLANK:5}} to critical reading."
                    )
                    .to_string(),
                    mcq_options: None,
                    data_incomplete: false,
                    warning_message: None,
                }],
            },
            WidgetGroup {
                group_id: format!("{test_key}_P3_G3"),
                domain: Domain::Reading,
                question_start: 37,
                question_end: 40,
                widget_type: WidgetType::YnngSegmented,
                group_title: Some("Writer's Claims".to_string()),
                instruction_text:
                    "Do the following statements agree with the claims of the writer in Passage 3?"
                        .to_string(),
                image_url: None,
                shared_options: Vec::new(),
                shared_option_display_mode: None,
                items: (37..=40)
                    .map(|q| WidgetItem {
                        row_index: u32::from(q),
                        question_numbers: vec![q],
                        prompt_template: format!(
                            "Claim {q}: Clear explanations help readers remember corrected facts."
                        ),
                        mcq_options: None,
                        data_incomplete: false,
                        warning_message: None,
                    })
                    .collect(),
            },
        ],
    };

    vec![p1, p2, p3]
}

/// IELTS Academic Reading practice screen with Passage/Questions/Split switcher,
/// Passage 1–3 tabs, `Source Serif 4` editorial reader, and 1–40 question navigator.
#[component]
pub fn ReadingScreen(
    test_key: String,
    #[props(optional)] passages_override: Option<Vec<ReadingPassageView>>,
    #[props(optional)] media_base_url: Option<String>,
    on_back: EventHandler<()>,
    on_submit: EventHandler<AnswerMap>,
) -> Element {
    let passages = passages_override.unwrap_or_else(|| fallback_reading_passages(&test_key));
    let mut active_passage_idx = use_signal(|| 0usize);
    let mut view_mode = use_signal(|| ReadingViewMode::Passage);
    let mut reader_font_px = use_signal(|| DEFAULT_READER_FONT_PX);
    let mut show_navigator = use_signal(|| false);
    let mut active_question = use_signal(|| 1u16);
    let mut answers = use_signal(AnswerMap::new);

    let total_questions: u16 = passages
        .iter()
        .map(|p| p.total_questions)
        .sum::<u16>()
        .max(1);
    let current_answers = answers();
    let answered_total: usize = (1..=total_questions)
        .filter(|&q| is_question_answered(&current_answers, &passages, q))
        .count();
    let progress_pct =
        ((answered_total as f32) / (f32::from(total_questions)) * 100.0).clamp(0.0, 100.0);

    let safe_idx = active_passage_idx().min(passages.len().saturating_sub(1));
    let active_passage = passages.get(safe_idx).cloned();
    let current_mode = view_mode();
    let font_size = reader_font_px();

    rsx! {
        section { class: "practice-screen reading-screen",
            header { class: "practice-header",
                div { class: "practice-header__top",
                    button {
                        r#type: "button",
                        class: "icon-back-btn",
                        aria_label: "Back to Home",
                        onclick: move |_| on_back.call(()),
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
                    div { class: "reading-header__actions",
                        button {
                            r#type: "button",
                            class: if show_navigator() {
                                "nav-grid-toggle nav-grid-toggle--active tabular-nums"
                            } else {
                                "nav-grid-toggle tabular-nums"
                            },
                            onclick: move |_| show_navigator.set(!show_navigator()),
                            "Q1–{total_questions}"
                        }
                        span { class: "practice-suite-pill tabular-nums", "{test_key}" }
                    }
                }

                ProgressBar {
                    value: progress_pct,
                    variant: if answered_total >= usize::from(total_questions) {
                        ProgressVariant::AmberHighBand
                    } else {
                        ProgressVariant::Glacier
                    },
                    label: "Academic Reading Progress".to_string(),
                    value_text: format!("{answered_total} / {total_questions} answered"),
                }

                div {
                    class: "passage-switcher",
                    role: "tablist",
                    aria_label: "Reading passages 1 to 3",
                    for (idx, p) in passages.iter().enumerate() {
                        {
                            let is_active = idx == safe_idx;
                            let done = passage_answered_count(&current_answers, &passages, p);
                            let tab_class = if is_active {
                                "part-tab part-tab--active"
                            } else {
                                "part-tab"
                            };
                            let q_start = p.question_start;
                            rsx! {
                                button {
                                    key: "{p.code}",
                                    r#type: "button",
                                    role: "tab",
                                    aria_selected: if is_active { "true" } else { "false" },
                                    class: "{tab_class}",
                                    onclick: move |_| {
                                        active_passage_idx.set(idx);
                                        active_question.set(q_start);
                                    },
                                    span { class: "part-tab__label", "Passage {p.passage_number}" }
                                    span { class: "part-tab__count tabular-nums",
                                        "{done}/{p.total_questions}"
                                    }
                                }
                            }
                        }
                    }
                }

                div {
                    class: "reading-mode-bar",
                    role: "tablist",
                    aria_label: "Reading layout mode",
                    for (mode, label) in [
                        (ReadingViewMode::Passage, "Passage"),
                        (ReadingViewMode::Questions, "Questions"),
                        (ReadingViewMode::Split, "Split View"),
                    ] {
                        {
                            let active = current_mode == mode;
                            rsx! {
                                button {
                                    key: "{label}",
                                    r#type: "button",
                                    role: "tab",
                                    aria_selected: if active { "true" } else { "false" },
                                    class: if active {
                                        "reading-mode-btn reading-mode-btn--active"
                                    } else {
                                        "reading-mode-btn"
                                    },
                                    onclick: move |_| view_mode.set(mode),
                                    "{label}"
                                }
                            }
                        }
                    }
                }
            }

            if show_navigator() {
                div {
                    class: "question-navigator",
                    aria_label: "Question number navigator 1 to 40",
                    div { class: "question-navigator__header",
                        span { class: "question-navigator__title",
                            "Jump to Question (1–{total_questions})"
                        }
                        span { class: "question-navigator__legend",
                            "Blue = answered · Active = Q{active_question()}"
                        }
                    }
                    div { class: "question-navigator__grid",
                        for q_num in 1..=total_questions {
                            {
                                let answered = is_question_answered(
                                    &current_answers,
                                    &passages,
                                    q_num,
                                );
                                let is_current = active_question() == q_num;
                                let pill_class = match (is_current, answered) {
                                    (true, _) => "qnav-btn qnav-btn--current tabular-nums",
                                    (false, true) => "qnav-btn qnav-btn--answered tabular-nums",
                                    (false, false) => "qnav-btn tabular-nums",
                                };
                                let passages_ref = passages.clone();
                                rsx! {
                                    button {
                                        key: "qnav-{q_num}",
                                        r#type: "button",
                                        class: "{pill_class}",
                                        aria_label: "Jump to question {q_num}",
                                        onclick: move |_| {
                                            active_question.set(q_num);
                                            if let Some(p_idx) = passage_index_for_question(
                                                &passages_ref,
                                                q_num,
                                            ) {
                                                active_passage_idx.set(p_idx);
                                            }
                                            if view_mode() == ReadingViewMode::Passage {
                                                view_mode.set(ReadingViewMode::Questions);
                                            }
                                            show_navigator.set(false);
                                        },
                                        "{q_num}"
                                    }
                                }
                            }
                        }
                    }
                }
            }

            if let Some(passage) = active_passage {
                if matches!(current_mode, ReadingViewMode::Passage | ReadingViewMode::Split) {
                    article {
                        class: if current_mode == ReadingViewMode::Split {
                            "passage-reader passage-reader--split scroll-container"
                        } else {
                            "passage-reader"
                        },
                        div { class: "passage-reader__bar",
                            span { class: "passage-reader__tag",
                                "{passage.topic_label} · Q{passage.question_start}–{passage.question_end}"
                            }
                            div { class: "reader-font-controls",
                                button {
                                    r#type: "button",
                                    class: "reader-font-btn",
                                    aria_label: "Decrease reading font size",
                                    disabled: font_size <= MIN_READER_FONT_PX,
                                    onclick: move |_| {
                                        reader_font_px.set(clamp_reader_font_size(
                                            reader_font_px().saturating_sub(1),
                                        ));
                                    },
                                    "A−"
                                }
                                button {
                                    r#type: "button",
                                    class: "reader-font-btn",
                                    aria_label: "Increase reading font size",
                                    disabled: font_size >= MAX_READER_FONT_PX,
                                    onclick: move |_| {
                                        reader_font_px.set(clamp_reader_font_size(
                                            reader_font_px().saturating_add(1),
                                        ));
                                    },
                                    "A+"
                                }
                            }
                        }
                        h2 { class: "passage-reader__title", "{passage.title}" }
                        div {
                            class: "passage-reader__body",
                            style: "font-size: {font_size}px;",
                            for (p_idx, para) in split_passage_paragraphs(&passage.passage_text)
                                .into_iter()
                                .enumerate()
                            {
                                p {
                                    key: "{passage.code}-p-{p_idx}",
                                    class: "passage-reader__paragraph",
                                    "{para}"
                                }
                            }
                        }
                        if current_mode == ReadingViewMode::Passage {
                            TactileButton {
                                variant: ButtonVariant::Primary,
                                full_width: true,
                                onclick: move |_| view_mode.set(ReadingViewMode::Questions),
                                "Answer Q{passage.question_start}–{passage.question_end}"
                            }
                        }
                    }
                }

                if matches!(current_mode, ReadingViewMode::Questions | ReadingViewMode::Split) {
                    div { class: "practice-groups",
                        for group in passage.groups {
                            QuestionGroupRenderer {
                                key: "{group.group_id}",
                                group,
                                answers: current_answers.clone(),
                                media_base_url: media_base_url.clone(),
                                on_change: move |change: AnswerChange| {
                                    active_question.set(change.question_number);
                                    let mut next = answers();
                                    if change.values.is_empty() {
                                        next.remove(&change.question_number);
                                    } else {
                                        next.insert(change.question_number, change.values);
                                    }
                                    answers.set(next);
                                },
                            }
                        }
                    }
                }

                footer { class: "practice-footer",
                    div { class: "practice-footer__nav",
                        TactileButton {
                            variant: ButtonVariant::Secondary,
                            disabled: safe_idx == 0,
                            onclick: move |_| {
                                active_passage_idx.set(safe_idx.saturating_sub(1));
                            },
                            "Previous Passage"
                        }
                        if safe_idx + 1 < passages.len() {
                            TactileButton {
                                variant: ButtonVariant::Primary,
                                onclick: move |_| {
                                    active_passage_idx.set(safe_idx + 1);
                                },
                                "Next Passage"
                            }
                        } else {
                            TactileButton {
                                variant: ButtonVariant::AmberCta,
                                onclick: move |_| on_submit.call(answers()),
                                "Submit Test"
                            }
                        }
                    }
                    if safe_idx + 1 < passages.len() {
                        TactileButton {
                            variant: ButtonVariant::AmberCta,
                            full_width: true,
                            onclick: move |_| on_submit.call(answers()),
                            "Finish & Grade Reading ({answered_total}/{total_questions})"
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_reading_suite_spans_three_passages_and_40_questions() {
        let passages = fallback_reading_passages("C19_T1_R");
        assert_eq!(passages.len(), 3);
        let total: u16 = passages.iter().map(|p| p.total_questions).sum();
        assert_eq!(total, 40);

        assert_eq!(passage_index_for_question(&passages, 1), Some(0));
        assert_eq!(passage_index_for_question(&passages, 13), Some(0));
        assert_eq!(passage_index_for_question(&passages, 14), Some(1));
        assert_eq!(passage_index_for_question(&passages, 27), Some(2));
        assert_eq!(passage_index_for_question(&passages, 40), Some(2));
        assert_eq!(passage_index_for_question(&passages, 41), None);
    }

    #[test]
    fn models_c18_t3_r_data_incomplete_edge_case_on_questions_27_to_30() {
        let passages = fallback_reading_passages("C18_T3_R");
        let p3_g1 = &passages[2].groups[0];
        assert_eq!(p3_g1.group_id, "C18_T3_R_P3_G1");
        assert_eq!(p3_g1.items.len(), 4);
        assert!(p3_g1.items.iter().all(|it| it.data_incomplete));
        assert!(p3_g1.items.iter().all(|it| it.warning_message.is_some()));
    }

    #[test]
    fn splits_paragraphs_clamps_font_and_tracks_answered_counts() {
        let paras = split_passage_paragraphs("Para one.\n\n  Para two. \n\n");
        assert_eq!(paras, vec!["Para one.", "Para two."]);
        assert_eq!(clamp_reader_font_size(12), 15);
        assert_eq!(clamp_reader_font_size(18), 18);
        assert_eq!(clamp_reader_font_size(30), 21);

        let passages = fallback_reading_passages("C19_T1_R");
        let mut answers = AnswerMap::new();
        answers.insert(1, vec!["TRUE".to_string()]);
        answers.insert(14, vec!["i".to_string()]);
        answers.insert(27, vec!["B".to_string()]);

        assert_eq!(passage_answered_count(&answers, &passages, &passages[0]), 1);
        assert_eq!(passage_answered_count(&answers, &passages, &passages[1]), 1);
        assert_eq!(passage_answered_count(&answers, &passages, &passages[2]), 1);
    }
}

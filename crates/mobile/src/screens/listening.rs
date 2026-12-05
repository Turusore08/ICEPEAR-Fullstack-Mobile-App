use dioxus::prelude::*;
use shared::{Domain, PublicSection, PublicSuite, SharedOptionDisplayMode, WidgetType};

use crate::components::widgets::{
    AnswerChange, AnswerMap, QuestionGroupRenderer, WidgetGroup, WidgetItem, WidgetOption,
};
use crate::components::{
    ButtonVariant, ProgressBar, ProgressVariant, StickyAudioPlayer, TactileButton,
};

/// `PartialEq`-enabled view model for one IELTS Listening part (Part 1–4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListeningSectionView {
    pub code: String,
    pub part_number: u16,
    pub title: String,
    pub audio_url: Option<String>,
    pub question_start: u16,
    pub question_end: u16,
    pub total_questions: u16,
    pub groups: Vec<WidgetGroup>,
}

impl From<&PublicSection> for ListeningSectionView {
    fn from(section: &PublicSection) -> Self {
        Self {
            code: section.code.clone(),
            part_number: section.part_or_passage_number,
            title: section.title.clone(),
            audio_url: section.audio_url.clone(),
            question_start: section.question_start,
            question_end: section.question_end,
            total_questions: section.total_questions,
            groups: section.groups.iter().map(WidgetGroup::from).collect(),
        }
    }
}

/// Extracts all Listening part view models from a loaded [`PublicSuite`].
#[allow(dead_code)]
pub fn listening_sections_from_suite(suite: &PublicSuite) -> Vec<ListeningSectionView> {
    suite
        .sections
        .iter()
        .map(ListeningSectionView::from)
        .collect()
}

/// Counts answered questions inside a single Listening section (including pair checkboxes).
pub fn section_answered_count(answers: &AnswerMap, section: &ListeningSectionView) -> usize {
    let mut answered = 0usize;
    for group in &section.groups {
        for item in &group.items {
            if group.widget_type == WidgetType::McqPairCheckbox {
                let mut count = 0usize;
                for &q_num in &item.question_numbers {
                    if let Some(vals) = answers.get(&q_num) {
                        count += vals.iter().filter(|v| !v.trim().is_empty()).count();
                    }
                }
                answered += count.min(item.question_numbers.len());
            } else {
                for &q_num in &item.question_numbers {
                    let has_answer = answers
                        .get(&q_num)
                        .and_then(|vals| vals.first())
                        .map(|v| !v.trim().is_empty())
                        .unwrap_or(false);
                    if has_answer {
                        answered += 1;
                    }
                }
            }
        }
    }
    answered
}

/// Counts total answered questions across all Listening sections (0..=40).
pub fn total_answered_questions(answers: &AnswerMap, sections: &[ListeningSectionView]) -> usize {
    sections
        .iter()
        .map(|sec| section_answered_count(answers, sec))
        .sum()
}

/// Builds a complete 4-part, 40-question offline Listening preview for `test_key`
/// until `F21` wires live `GET /api/v1/suites/:testKey` fetching.
pub fn fallback_listening_sections(test_key: &str) -> Vec<ListeningSectionView> {
    let p1 = ListeningSectionView {
        code: format!("{test_key}_P1"),
        part_number: 1,
        title: "Hinchingbrooke Country Park".to_string(),
        audio_url: Some(format!("/api/media/{test_key}_P1?kind=audio")),
        question_start: 1,
        question_end: 10,
        total_questions: 10,
        groups: vec![WidgetGroup {
            group_id: format!("{test_key}_P1_G1"),
            domain: Domain::Listening,
            question_start: 1,
            question_end: 10,
            widget_type: WidgetType::FillInInlineText,
            group_title: Some("Park Educational Visits".to_string()),
            instruction_text: "Write ONE WORD AND/OR A NUMBER for each answer.".to_string(),
            image_url: None,
            shared_options: Vec::new(),
            shared_option_display_mode: None,
            items: vec![WidgetItem {
                row_index: 1,
                question_numbers: (1..=10).collect(),
                prompt_template: concat!(
                    "The park\n",
                    "Area: {{BLANK:0}} hectares\n",
                    "Wetland: lakes, ponds and a {{BLANK:1}}\n",
                    "Science: collecting {{BLANK:2}} about pond life\n",
                    "Geography: reading a {{BLANK:3}} accurately\n",
                    "Leisure: greeting park {{BLANK:4}}\n",
                    "Sensory trail: listening to forest {{BLANK:5}}\n",
                    "Benefits: children gain {{BLANK:6}} outdoors\n",
                    "Teamwork: building practical {{BLANK:7}}\n",
                    "Cost per child: £{{BLANK:8}}\n",
                    "Adults accompanying: free for group {{BLANK:9}}"
                )
                .to_string(),
                mcq_options: None,
                data_incomplete: false,
                warning_message: None,
            }],
        }],
    };

    let p2_options = vec![
        WidgetOption {
            key: "A".to_string(),
            label: "Going to a theme park.".to_string(),
        },
        WidgetOption {
            key: "B".to_string(),
            label: "Experiencing a river trip.".to_string(),
        },
        WidgetOption {
            key: "C".to_string(),
            label: "Visiting a cheese factory.".to_string(),
        },
    ];
    let map_letters: Vec<WidgetOption> = ["A", "B", "C", "D", "E", "F", "G", "H"]
        .iter()
        .map(|k| WidgetOption {
            key: (*k).to_string(),
            label: (*k).to_string(),
        })
        .collect();

    let p2 = ListeningSectionView {
        code: format!("{test_key}_P2"),
        part_number: 2,
        title: "Stanthorpe Twinning Association".to_string(),
        audio_url: Some(format!("/api/media/{test_key}_P2?kind=audio")),
        question_start: 11,
        question_end: 20,
        total_questions: 10,
        groups: vec![
            WidgetGroup {
                group_id: format!("{test_key}_P2_G1"),
                domain: Domain::Listening,
                question_start: 11,
                question_end: 15,
                widget_type: WidgetType::McqSingleRadio,
                group_title: Some("Community Exchange Highlights".to_string()),
                instruction_text: "Choose the correct letter, A, B or C.".to_string(),
                image_url: None,
                shared_options: Vec::new(),
                shared_option_display_mode: None,
                items: (11..=15)
                    .map(|q| WidgetItem {
                        row_index: u32::from(q),
                        question_numbers: vec![q],
                        prompt_template: format!(
                            "During visit highlight #{}, members especially enjoyed",
                            q - 10
                        ),
                        mcq_options: Some(p2_options.clone()),
                        data_incomplete: false,
                        warning_message: None,
                    })
                    .collect(),
            },
            WidgetGroup {
                group_id: format!("{test_key}_P2_G2"),
                domain: Domain::Listening,
                question_start: 16,
                question_end: 20,
                widget_type: WidgetType::MapLabeling,
                group_title: Some("Twinning Park Map".to_string()),
                instruction_text: "Label the map below. Choose the correct letter, A–H."
                    .to_string(),
                image_url: None,
                shared_options: map_letters,
                shared_option_display_mode: Some(SharedOptionDisplayMode::None),
                items: [
                    (16, "Farm shop"),
                    (17, "Disabled entry"),
                    (18, "Adventure playground"),
                    (19, "Kitchen gardens"),
                    (20, "The Temple of the Four Winds"),
                ]
                .into_iter()
                .map(|(q, label)| WidgetItem {
                    row_index: u32::from(q),
                    question_numbers: vec![q],
                    prompt_template: label.to_string(),
                    mcq_options: None,
                    data_incomplete: false,
                    warning_message: None,
                })
                .collect(),
            },
        ],
    };

    let pair_opts = vec![
        WidgetOption {
            key: "A".to_string(),
            label: "Receiving support from local restaurants.".to_string(),
        },
        WidgetOption {
            key: "B".to_string(),
            label: "Finding a good way to prevent waste.".to_string(),
        },
        WidgetOption {
            key: "C".to_string(),
            label: "Overcoming problems in a basic process.".to_string(),
        },
        WidgetOption {
            key: "D".to_string(),
            label: "Experimenting with designs and colours.".to_string(),
        },
        WidgetOption {
            key: "E".to_string(),
            label: "Sharing research findings with peers.".to_string(),
        },
    ];
    let matching_opts = vec![
        WidgetOption {
            key: "A".to_string(),
            label: "This is only relevant to young people.".to_string(),
        },
        WidgetOption {
            key: "B".to_string(),
            label: "This may have disappointing results.".to_string(),
        },
        WidgetOption {
            key: "C".to_string(),
            label: "This already seems to be widespread.".to_string(),
        },
        WidgetOption {
            key: "D".to_string(),
            label: "Retailers should do more to encourage this.".to_string(),
        },
    ];

    let p3 = ListeningSectionView {
        code: format!("{test_key}_P3"),
        part_number: 3,
        title: "Sustainable Food Research".to_string(),
        audio_url: Some(format!("/api/media/{test_key}_P3?kind=audio")),
        question_start: 21,
        question_end: 30,
        total_questions: 10,
        groups: vec![
            WidgetGroup {
                group_id: format!("{test_key}_P3_G1"),
                domain: Domain::Listening,
                question_start: 21,
                question_end: 24,
                widget_type: WidgetType::McqPairCheckbox,
                group_title: Some("Project Reflections".to_string()),
                instruction_text: "Choose TWO letters, A–E.".to_string(),
                image_url: None,
                shared_options: pair_opts,
                shared_option_display_mode: Some(SharedOptionDisplayMode::Letters),
                items: vec![
                    WidgetItem {
                        row_index: 21,
                        question_numbers: vec![21, 22],
                        prompt_template:
                            "Which TWO things did Colin find most satisfying about his project?"
                                .to_string(),
                        mcq_options: None,
                        data_incomplete: false,
                        warning_message: None,
                    },
                    WidgetItem {
                        row_index: 23,
                        question_numbers: vec![23, 24],
                        prompt_template:
                            "Which TWO future uses for the technology are mentioned?".to_string(),
                        mcq_options: None,
                        data_incomplete: false,
                        warning_message: None,
                    },
                ],
            },
            WidgetGroup {
                group_id: format!("{test_key}_P3_G2"),
                domain: Domain::Listening,
                question_start: 25,
                question_end: 30,
                widget_type: WidgetType::MatchingDropdown,
                group_title: Some("Food Waste Initiatives".to_string()),
                instruction_text: "Match each initiative with the students' opinion, A–D."
                    .to_string(),
                image_url: None,
                shared_options: matching_opts,
                shared_option_display_mode: Some(SharedOptionDisplayMode::Letters),
                items: [
                    (25, "Use of local products"),
                    (26, "Donating surplus food"),
                    (27, "Composting school lunches"),
                    (28, "Flexible portion sizes"),
                    (29, "Clearer date labels"),
                    (30, "Community fridge hubs"),
                ]
                .into_iter()
                .map(|(q, label)| WidgetItem {
                    row_index: u32::from(q),
                    question_numbers: vec![q],
                    prompt_template: label.to_string(),
                    mcq_options: None,
                    data_incomplete: false,
                    warning_message: None,
                })
                .collect(),
            },
        ],
    };

    let p4 = ListeningSectionView {
        code: format!("{test_key}_P4"),
        part_number: 4,
        title: "Céide Fields Archaeology".to_string(),
        audio_url: Some(format!("/api/media/{test_key}_P4?kind=audio")),
        question_start: 31,
        question_end: 40,
        total_questions: 10,
        groups: vec![WidgetGroup {
            group_id: format!("{test_key}_P4_G1"),
            domain: Domain::Listening,
            question_start: 31,
            question_end: 40,
            widget_type: WidgetType::FillInInlineText,
            group_title: Some("Neolithic Farming Notes".to_string()),
            instruction_text: "Write ONE WORD ONLY for each answer.".to_string(),
            image_url: None,
            shared_options: Vec::new(),
            shared_option_display_mode: None,
            items: vec![WidgetItem {
                row_index: 31,
                question_numbers: (31..=40).collect(),
                prompt_template: concat!(
                    "Discovery\n",
                    "- Stones beneath the bog surface were once {{BLANK:0}}.\n",
                    "- The teacher's {{BLANK:1}} became an archaeologist.\n",
                    "Bog formation\n",
                    "- Peat was traditionally cut for {{BLANK:2}}.\n",
                    "- Lack of {{BLANK:3}} preserved organic remains.\n",
                    "Field layout\n",
                    "- Stone enclosures formed {{BLANK:4}} shapes.\n",
                    "- Pine trees were used to make {{BLANK:5}}.\n",
                    "- Each farm supported one extended {{BLANK:6}}.\n",
                    "- Cattle grazed outdoors even during {{BLANK:7}}.\n",
                    "Decline\n",
                    "- Over time the {{BLANK:8}} became less fertile.\n",
                    "- Heavier {{BLANK:9}} accelerated bog growth."
                )
                .to_string(),
                mcq_options: None,
                data_incomplete: false,
                warning_message: None,
            }],
        }],
    };

    vec![p1, p2, p3, p4]
}

/// IELTS Listening practice screen with 1–40 progress header, Part 1–4 switcher,
/// sticky Boreas audio deck, and exhaustive question group rendering.
#[component]
pub fn ListeningScreen(
    test_key: String,
    #[props(optional)] sections_override: Option<Vec<ListeningSectionView>>,
    #[props(optional)] media_base_url: Option<String>,
    on_back: EventHandler<()>,
    on_submit: EventHandler<AnswerMap>,
) -> Element {
    let sections = sections_override.unwrap_or_else(|| fallback_listening_sections(&test_key));
    let mut active_part_idx = use_signal(|| 0usize);
    let mut answers = use_signal(AnswerMap::new);

    let total_questions: usize = sections
        .iter()
        .map(|s| usize::from(s.total_questions))
        .sum::<usize>()
        .max(1);
    let current_answers = answers();
    let answered_total = total_answered_questions(&current_answers, &sections);
    let progress_pct = ((answered_total as f32) / (total_questions as f32) * 100.0).clamp(0.0, 100.0);

    let safe_idx = active_part_idx().min(sections.len().saturating_sub(1));
    let active_section = sections.get(safe_idx).cloned();

    rsx! {
        section { class: "practice-screen listening-screen",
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
                    span { class: "practice-suite-pill tabular-nums", "{test_key}" }
                }

                ProgressBar {
                    value: progress_pct,
                    variant: if answered_total >= total_questions {
                        ProgressVariant::AmberHighBand
                    } else {
                        ProgressVariant::Glacier
                    },
                    label: "Listening Progress".to_string(),
                    value_text: format!("{answered_total} / {total_questions} answered"),
                }

                div {
                    class: "part-switcher",
                    role: "tablist",
                    aria_label: "Listening parts 1 to 4",
                    for (idx, sec) in sections.iter().enumerate() {
                        {
                            let is_active = idx == safe_idx;
                            let part_done = section_answered_count(&current_answers, sec);
                            let tab_class = if is_active {
                                "part-tab part-tab--active"
                            } else {
                                "part-tab"
                            };
                            rsx! {
                                button {
                                    key: "{sec.code}",
                                    r#type: "button",
                                    role: "tab",
                                    aria_selected: if is_active { "true" } else { "false" },
                                    class: "{tab_class}",
                                    onclick: move |_| active_part_idx.set(idx),
                                    span { class: "part-tab__label", "Part {sec.part_number}" }
                                    span { class: "part-tab__count tabular-nums",
                                        "{part_done}/{sec.total_questions}"
                                    }
                                }
                            }
                        }
                    }
                }
            }

            if let Some(section) = active_section {
                div { class: "sticky-audio-slot",
                    StickyAudioPlayer {
                        part_label: format!(
                            "Part {} · Q{}–{}",
                            section.part_number, section.question_start, section.question_end
                        ),
                        track_title: section.title.clone(),
                        audio_url: section.audio_url.clone(),
                        media_base_url: media_base_url.clone(),
                    }
                }

                div { class: "practice-groups",
                    for group in section.groups {
                        QuestionGroupRenderer {
                            key: "{group.group_id}",
                            group,
                            answers: current_answers.clone(),
                            media_base_url: media_base_url.clone(),
                            on_change: move |change: AnswerChange| {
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

                footer { class: "practice-footer",
                    div { class: "practice-footer__nav",
                        TactileButton {
                            variant: ButtonVariant::Secondary,
                            disabled: safe_idx == 0,
                            onclick: move |_| {
                                active_part_idx.set(safe_idx.saturating_sub(1));
                            },
                            "Previous Part"
                        }
                        if safe_idx + 1 < sections.len() {
                            TactileButton {
                                variant: ButtonVariant::Primary,
                                onclick: move |_| {
                                    active_part_idx.set(safe_idx + 1);
                                },
                                "Next Part"
                            }
                        } else {
                            TactileButton {
                                variant: ButtonVariant::AmberCta,
                                onclick: move |_| on_submit.call(answers()),
                                "Submit Test"
                            }
                        }
                    }
                    if safe_idx + 1 < sections.len() {
                        TactileButton {
                            variant: ButtonVariant::AmberCta,
                            full_width: true,
                            onclick: move |_| on_submit.call(answers()),
                            "Finish & Grade Listening ({answered_total}/{total_questions})"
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
    fn fallback_listening_suite_spans_four_parts_and_40_questions() {
        let sections = fallback_listening_sections("C19_T1_L");
        assert_eq!(sections.len(), 4);

        let total: u16 = sections.iter().map(|s| s.total_questions).sum();
        assert_eq!(total, 40);
        assert_eq!(sections[0].question_start, 1);
        assert_eq!(sections[3].question_end, 40);
    }

    #[test]
    fn counts_answered_questions_across_inline_and_pair_widgets() {
        let sections = fallback_listening_sections("C19_T1_L");
        let mut answers = AnswerMap::new();
        answers.insert(1, vec!["69".to_string()]);
        answers.insert(2, vec!["stream".to_string()]);
        answers.insert(21, vec!["B".to_string(), "D".to_string()]);
        answers.insert(25, vec!["   ".to_string()]);

        assert_eq!(section_answered_count(&answers, &sections[0]), 2);
        assert_eq!(section_answered_count(&answers, &sections[2]), 2);
        assert_eq!(total_answered_questions(&answers, &sections), 4);
    }
}

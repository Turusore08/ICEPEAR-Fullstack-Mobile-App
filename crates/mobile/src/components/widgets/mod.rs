pub mod choice_and_matching;
pub mod text_and_segmented;
pub mod visual_and_essay;

use std::collections::BTreeMap;

use dioxus::prelude::*;
use shared::{
    Domain, Group, Item, OptionItem, PublicGroup, PublicItem, SharedOptionDisplayMode, WidgetType,
};

#[allow(unused_imports)]
pub use choice_and_matching::{
    fallback_abcd_options, format_question_range, format_shared_option, resolve_mcq_options,
    toggle_pair_selection, FillInWordBankSelectWidget, MatchingDropdownWidget,
    McqPairCheckboxWidget, McqSingleRadioWidget,
};
#[allow(unused_imports)]
pub use text_and_segmented::{
    parse_prompt_lines, FillInInlineTextWidget, PromptSegment, ShortAnswerTextWidget,
    TfngSegmentedWidget, YnngSegmentedWidget, TFNG_CHOICES, YNNG_CHOICES,
};
#[allow(unused_imports)]
pub use visual_and_essay::{
    clamp_zoom_percent, count_essay_words, essay_min_words, resolve_media_url,
    DiagramDotFillInWidget, EssayEditorWidget, MapLabelingWidget, ZoomableImageCard,
    MAX_ZOOM_PERCENT, MIN_ZOOM_PERCENT, WRITING_TASK_1_MIN_WORDS, WRITING_TASK_2_MIN_WORDS,
};

use crate::components::Card;

/// Map of IELTS question number (1..=40) to user response values.
pub type AnswerMap = BTreeMap<u16, Vec<String>>;

/// Change payload emitted by IELTS question widgets when the user updates an answer.
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnswerChange {
    pub question_number: u16,
    pub values: Vec<String>,
}

/// `PartialEq`-enabled option item for memoized Dioxus question widgets.
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WidgetOption {
    pub key: String,
    pub label: String,
}

impl From<&OptionItem> for WidgetOption {
    fn from(opt: &OptionItem) -> Self {
        Self {
            key: opt.key.clone(),
            label: opt.label.clone(),
        }
    }
}

/// `PartialEq`-enabled view model for rendering an IELTS question item in Dioxus.
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WidgetItem {
    pub row_index: u32,
    pub question_numbers: Vec<u16>,
    pub prompt_template: String,
    pub mcq_options: Option<Vec<WidgetOption>>,
    pub data_incomplete: bool,
    pub warning_message: Option<String>,
}

impl From<&PublicItem> for WidgetItem {
    fn from(item: &PublicItem) -> Self {
        Self {
            row_index: item.row_index,
            question_numbers: item.question_numbers.clone(),
            prompt_template: item.prompt_template.clone(),
            mcq_options: item
                .mcq_options
                .as_ref()
                .map(|opts| opts.iter().map(WidgetOption::from).collect()),
            data_incomplete: item.data_incomplete.unwrap_or(false),
            warning_message: item.warning_message.clone(),
        }
    }
}

impl From<&Item> for WidgetItem {
    fn from(item: &Item) -> Self {
        Self {
            row_index: item.row_index,
            question_numbers: item.question_numbers.clone(),
            prompt_template: item.prompt_template.clone(),
            mcq_options: item
                .mcq_options
                .as_ref()
                .map(|opts| opts.iter().map(WidgetOption::from).collect()),
            data_incomplete: item.data_incomplete.unwrap_or(false),
            warning_message: item.warning_message.clone(),
        }
    }
}

/// `PartialEq`-enabled view model for rendering an entire IELTS question group.
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WidgetGroup {
    pub group_id: String,
    pub domain: Domain,
    pub question_start: u16,
    pub question_end: u16,
    pub widget_type: WidgetType,
    pub group_title: Option<String>,
    pub instruction_text: String,
    pub image_url: Option<String>,
    pub shared_options: Vec<WidgetOption>,
    pub shared_option_display_mode: Option<SharedOptionDisplayMode>,
    pub items: Vec<WidgetItem>,
}

impl From<&PublicGroup> for WidgetGroup {
    fn from(group: &PublicGroup) -> Self {
        Self {
            group_id: group.group_id.clone(),
            domain: group.domain,
            question_start: group.question_start,
            question_end: group.question_end,
            widget_type: group.widget_type,
            group_title: group.group_title.clone(),
            instruction_text: group.instruction_text.clone(),
            image_url: group.image_url.clone(),
            shared_options: group
                .shared_options
                .as_ref()
                .map(|opts| opts.iter().map(WidgetOption::from).collect())
                .unwrap_or_default(),
            shared_option_display_mode: group.shared_option_display_mode,
            items: group.items.iter().map(WidgetItem::from).collect(),
        }
    }
}

impl From<&Group> for WidgetGroup {
    fn from(group: &Group) -> Self {
        Self {
            group_id: group.group_id.clone(),
            domain: group.domain,
            question_start: group.question_start,
            question_end: group.question_end,
            widget_type: group.widget_type,
            group_title: group.group_title.clone(),
            instruction_text: group.instruction_text.clone(),
            image_url: group.image_url.clone(),
            shared_options: group
                .shared_options
                .as_ref()
                .map(|opts| opts.iter().map(WidgetOption::from).collect())
                .unwrap_or_default(),
            shared_option_display_mode: group.shared_option_display_mode,
            items: group.items.iter().map(WidgetItem::from).collect(),
        }
    }
}

/// Returns a clean user-facing label for each of the 11 IELTS `WidgetType` variants.
#[allow(dead_code)]
pub const fn widget_kind_label(widget_type: WidgetType) -> &'static str {
    match widget_type {
        WidgetType::FillInInlineText => "Note Completion",
        WidgetType::McqPairCheckbox => "Choose Two Letters",
        WidgetType::MatchingDropdown => "Matching",
        WidgetType::McqSingleRadio => "Multiple Choice",
        WidgetType::EssayEditor => "Academic Essay",
        WidgetType::TfngSegmented => "True / False / Not Given",
        WidgetType::YnngSegmented => "Yes / No / Not Given",
        WidgetType::FillInWordBankSelect => "Summary Word Bank",
        WidgetType::MapLabeling => "Map Labeling",
        WidgetType::ShortAnswerText => "Short Answer",
        WidgetType::DiagramDotFillIn => "Diagram Labeling",
    }
}

/// Returns the first saved string answer for `question_number`, or an empty string.
#[allow(dead_code)]
pub fn first_answer(answers: &AnswerMap, question_number: u16) -> String {
    answers
        .get(&question_number)
        .and_then(|vals| vals.first())
        .cloned()
        .unwrap_or_default()
}

/// Exhaustive router component that renders any [`WidgetGroup`] across all 11 IELTS
/// [`WidgetType`] variants without panics or unimplemented branches.
#[allow(dead_code)]
#[component]
pub fn QuestionGroupRenderer(
    group: WidgetGroup,
    answers: AnswerMap,
    on_change: EventHandler<AnswerChange>,
    #[props(optional)] media_base_url: Option<String>,
    #[props(default = false)] read_only: bool,
) -> Element {
    let range_copy = if group.domain == Domain::Writing {
        format!("Task {}", group.question_start)
    } else if group.question_start == group.question_end {
        format!("Question {}", group.question_start)
    } else {
        format!("Questions {}–{}", group.question_start, group.question_end)
    };
    let kind_label = widget_kind_label(group.widget_type);
    let image_caption = group
        .group_title
        .clone()
        .unwrap_or_else(|| format!("{range_copy} visual stimulus"));

    rsx! {
        Card {
            div { class: "question-group",
                header { class: "question-group__header",
                    div { class: "question-group__meta",
                        span { class: "question-group__range tabular-nums", "{range_copy}" }
                        span { class: "question-group__kind", "{kind_label}" }
                    }
                    if let Some(title) = &group.group_title {
                        if !title.trim().is_empty() {
                            h3 { class: "question-group__title", "{title}" }
                        }
                    }
                    if !group.instruction_text.trim().is_empty() {
                        p { class: "question-group__instruction", "{group.instruction_text}" }
                    }
                }

                if let Some(image_url) = &group.image_url {
                    ZoomableImageCard {
                        image_url: image_url.clone(),
                        caption: image_caption,
                        media_base_url: media_base_url.clone(),
                    }
                }

                div { class: "question-group__items",
                    for item in group.items {
                        div {
                            key: "{group.group_id}-{item.row_index}",
                            class: "question-group__item",
                            match group.widget_type {
                                WidgetType::FillInInlineText => rsx! {
                                    FillInInlineTextWidget {
                                        item,
                                        answers: answers.clone(),
                                        on_change,
                                        read_only,
                                    }
                                },
                                WidgetType::ShortAnswerText => rsx! {
                                    ShortAnswerTextWidget {
                                        item,
                                        answers: answers.clone(),
                                        on_change,
                                        read_only,
                                    }
                                },
                                WidgetType::TfngSegmented => rsx! {
                                    TfngSegmentedWidget {
                                        item,
                                        answers: answers.clone(),
                                        on_change,
                                        read_only,
                                    }
                                },
                                WidgetType::YnngSegmented => rsx! {
                                    YnngSegmentedWidget {
                                        item,
                                        answers: answers.clone(),
                                        on_change,
                                        read_only,
                                    }
                                },
                                WidgetType::McqSingleRadio => rsx! {
                                    McqSingleRadioWidget {
                                        item,
                                        answers: answers.clone(),
                                        on_change,
                                        read_only,
                                    }
                                },
                                WidgetType::McqPairCheckbox => rsx! {
                                    McqPairCheckboxWidget {
                                        item,
                                        shared_options: group.shared_options.clone(),
                                        answers: answers.clone(),
                                        on_change,
                                        read_only,
                                    }
                                },
                                WidgetType::MatchingDropdown => rsx! {
                                    MatchingDropdownWidget {
                                        item,
                                        shared_options: group.shared_options.clone(),
                                        display_mode: group.shared_option_display_mode,
                                        answers: answers.clone(),
                                        on_change,
                                        read_only,
                                    }
                                },
                                WidgetType::FillInWordBankSelect => rsx! {
                                    FillInWordBankSelectWidget {
                                        item,
                                        shared_options: group.shared_options.clone(),
                                        display_mode: group.shared_option_display_mode,
                                        answers: answers.clone(),
                                        on_change,
                                        read_only,
                                    }
                                },
                                WidgetType::MapLabeling => rsx! {
                                    MapLabelingWidget {
                                        item,
                                        shared_options: group.shared_options.clone(),
                                        answers: answers.clone(),
                                        on_change,
                                        read_only,
                                    }
                                },
                                WidgetType::DiagramDotFillIn => rsx! {
                                    DiagramDotFillInWidget {
                                        item,
                                        answers: answers.clone(),
                                        on_change,
                                        read_only,
                                    }
                                },
                                WidgetType::EssayEditor => rsx! {
                                    EssayEditorWidget {
                                        item,
                                        answers: answers.clone(),
                                        on_change,
                                        read_only,
                                    }
                                },
                            }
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
    fn maps_all_eleven_widget_types_to_user_facing_labels() {
        let all_widgets = [
            WidgetType::FillInInlineText,
            WidgetType::McqPairCheckbox,
            WidgetType::MatchingDropdown,
            WidgetType::McqSingleRadio,
            WidgetType::EssayEditor,
            WidgetType::TfngSegmented,
            WidgetType::YnngSegmented,
            WidgetType::FillInWordBankSelect,
            WidgetType::MapLabeling,
            WidgetType::ShortAnswerText,
            WidgetType::DiagramDotFillIn,
        ];

        for wt in all_widgets {
            let label = widget_kind_label(wt);
            assert!(!label.is_empty());
            assert!(!label.contains('_'), "user-facing label must not leak enum syntax: {label}");
        }
    }

    #[test]
    fn converts_group_and_public_group_into_widget_group() {
        let group = Group {
            group_id: "C19_T1_L_P2_G2".to_string(),
            code: "C19_T1_L_P2".to_string(),
            domain: Domain::Listening,
            question_start: 16,
            question_end: 20,
            widget_type: WidgetType::MapLabeling,
            group_title: Some("Stanthorpe Twinning Park".to_string()),
            instruction_text: "Label the map below.".to_string(),
            image_url: Some("/api/media/abc?kind=image".to_string()),
            shared_options: Some(vec![OptionItem {
                key: "A".to_string(),
                label: "A".to_string(),
            }]),
            shared_option_display_mode: Some(SharedOptionDisplayMode::None),
            items: vec![Item {
                row_index: 16,
                question_numbers: vec![16],
                prompt_template: "Farm shop".to_string(),
                accepted_answers: vec![vec!["G".to_string()]],
                mcq_options: None,
                raw_correct_answer: "G".to_string(),
                data_incomplete: None,
                warning_message: None,
            }],
        };

        let public_group = PublicGroup::from(&group);
        let wg_public = WidgetGroup::from(&public_group);
        let wg_raw = WidgetGroup::from(&group);
        assert_eq!(wg_public, wg_raw);
        assert_eq!(wg_public.widget_type, WidgetType::MapLabeling);
        assert_eq!(
            wg_public.image_url.as_deref(),
            Some("/api/media/abc?kind=image")
        );
    }
}

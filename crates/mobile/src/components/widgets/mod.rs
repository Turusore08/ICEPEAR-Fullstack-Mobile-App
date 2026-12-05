pub mod choice_and_matching;
pub mod text_and_segmented;

use std::collections::BTreeMap;

use shared::{Item, OptionItem, PublicItem};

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

/// Returns the first saved string answer for `question_number`, or an empty string.
#[allow(dead_code)]
pub fn first_answer(answers: &AnswerMap, question_number: u16) -> String {
    answers
        .get(&question_number)
        .and_then(|vals| vals.first())
        .cloned()
        .unwrap_or_default()
}

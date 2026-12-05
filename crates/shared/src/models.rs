use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Domain {
    Listening,
    Reading,
    Writing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum WidgetType {
    FillInInlineText,
    McqPairCheckbox,
    MatchingDropdown,
    McqSingleRadio,
    EssayEditor,
    TfngSegmented,
    YnngSegmented,
    FillInWordBankSelect,
    MapLabeling,
    ShortAnswerText,
    DiagramDotFillIn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SharedOptionDisplayMode {
    Roman,
    Letters,
    WordBank,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MascotState {
    IdleWelcome,
    Listening { is_playing: bool },
    SpeakingPartner { is_ai_speaking: bool },
    Celebration,
    SupportiveThinking,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NormalizedDataset {
    pub generated_at: String,
    pub total_rows_processed: u32,
    pub suites: Vec<Suite>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Suite {
    pub test_key: String,
    pub book: String,
    pub book_number: u16,
    pub test_number: u16,
    pub domain: Domain,
    pub total_questions: u16,
    pub sections: Vec<Section>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Section {
    pub code: String,
    pub book: String,
    pub book_number: u16,
    pub test_number: u16,
    pub domain: Domain,
    pub part_or_passage_number: u16,
    pub topic_label: String,
    pub title: String,
    pub passage_text: String,
    pub audio_url: Option<String>,
    pub question_start: u16,
    pub question_end: u16,
    pub total_questions: u16,
    pub groups: Vec<Group>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OptionItem {
    pub key: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    pub group_id: String,
    pub code: String,
    pub domain: Domain,
    pub question_start: u16,
    pub question_end: u16,
    pub widget_type: WidgetType,
    pub group_title: Option<String>,
    pub instruction_text: String,
    pub image_url: Option<String>,
    pub shared_options: Option<Vec<OptionItem>>,
    pub shared_option_display_mode: Option<SharedOptionDisplayMode>,
    pub items: Vec<Item>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub row_index: u32,
    pub question_numbers: Vec<u16>,
    pub prompt_template: String,
    pub accepted_answers: Vec<Vec<String>>,
    pub mcq_options: Option<Vec<OptionItem>>,
    pub raw_correct_answer: String,
    pub data_incomplete: Option<bool>,
    pub warning_message: Option<String>,
}

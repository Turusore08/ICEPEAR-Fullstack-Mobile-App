use dioxus::prelude::*;

use super::{first_answer, AnswerChange, AnswerMap, WidgetItem};

/// Canonical choices for `WidgetType::TfngSegmented`.
pub const TFNG_CHOICES: [(&str, &str); 3] = [
    ("A", "TRUE"),
    ("B", "FALSE"),
    ("C", "NOT GIVEN"),
];

/// Canonical choices for `WidgetType::YnngSegmented`.
pub const YNNG_CHOICES: [(&str, &str); 3] = [
    ("A", "YES"),
    ("B", "NO"),
    ("C", "NOT GIVEN"),
];

/// A single parsed segment inside one line of a `{{BLANK:n}}` prompt template.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PromptSegment {
    Text(String),
    Blank { index: usize },
}

/// Parses a multi-line `promptTemplate` into lines of literal text and `{{BLANK:n}}` slots.
pub fn parse_prompt_lines(template: &str) -> Vec<Vec<PromptSegment>> {
    template
        .split('\n')
        .map(parse_prompt_line)
        .collect()
}

fn parse_prompt_line(line: &str) -> Vec<PromptSegment> {
    let mut segments = Vec::new();
    let mut rest = line;

    while let Some(start) = rest.find("{{BLANK:") {
        if start > 0 {
            segments.push(PromptSegment::Text(rest[..start].to_string()));
        }

        let after_prefix = &rest[start + "{{BLANK:".len()..];
        if let Some(end) = after_prefix.find("}}") {
            let token = after_prefix[..end].trim();
            if let Ok(index) = token.parse::<usize>() {
                segments.push(PromptSegment::Blank { index });
            } else {
                let raw_end = start + "{{BLANK:".len() + end + "}}".len();
                segments.push(PromptSegment::Text(rest[start..raw_end].to_string()));
            }
            rest = &after_prefix[end + "}}".len()..];
        } else {
            segments.push(PromptSegment::Text(rest[start..].to_string()));
            rest = "";
            break;
        }
    }

    if !rest.is_empty() {
        segments.push(PromptSegment::Text(rest.to_string()));
    }

    segments
}

/// Checks whether `selected` matches a segmented choice by either its label (`"TRUE"`)
/// or its dataset option key (`"A"`), case-insensitively.
pub fn is_segmented_choice_selected(selected: &str, key: &str, label: &str) -> bool {
    let trimmed = selected.trim();
    if trimmed.is_empty() {
        return false;
    }
    trimmed.eq_ignore_ascii_case(label) || trimmed.eq_ignore_ascii_case(key)
}

/// Renders `WidgetType::FillInInlineText`, converting `{{BLANK:n}}` placeholders into
/// accessible >= 44px inline text inputs with zero layout shift.
#[allow(dead_code)]
#[component]
pub fn FillInInlineTextWidget(
    item: WidgetItem,
    answers: AnswerMap,
    on_change: EventHandler<AnswerChange>,
    #[props(default = false)] read_only: bool,
) -> Element {
    let lines = parse_prompt_lines(&item.prompt_template);

    rsx! {
        div { class: "widget-block widget-fill-inline",
            for (line_idx, segments) in lines.into_iter().enumerate() {
                if segments.is_empty() {
                    div { key: "spacer-{line_idx}", class: "fill-inline__spacer" }
                } else {
                    p { key: "line-{line_idx}", class: "fill-inline__line",
                        for (seg_idx, segment) in segments.into_iter().enumerate() {
                            match segment {
                                PromptSegment::Text(text) => rsx! {
                                    span { key: "txt-{line_idx}-{seg_idx}", "{text}" }
                                },
                                PromptSegment::Blank { index } => {
                                    let q_num = item
                                        .question_numbers
                                        .get(index)
                                        .copied()
                                        .unwrap_or((index + 1) as u16);
                                    let current_value = first_answer(&answers, q_num);
                                    let filled_class = if current_value.trim().is_empty() {
                                        "inline-blank"
                                    } else {
                                        "inline-blank inline-blank--filled"
                                    };

                                    rsx! {
                                        span {
                                            key: "blank-{line_idx}-{seg_idx}-{q_num}",
                                            class: "{filled_class}",
                                            span { class: "inline-blank__qnum tabular-nums",
                                                "{q_num}"
                                            }
                                            input {
                                                r#type: "text",
                                                class: "inline-blank__input",
                                                value: "{current_value}",
                                                placeholder: "Answer",
                                                aria_label: "Question {q_num} answer",
                                                autocomplete: "off",
                                                spellcheck: "false",
                                                readonly: read_only,
                                                disabled: read_only,
                                                oninput: move |evt| {
                                                    on_change.call(AnswerChange {
                                                        question_number: q_num,
                                                        values: vec![evt.value()],
                                                    });
                                                },
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Renders `WidgetType::ShortAnswerText` with a question badge, prompt, and 48px text input.
#[allow(dead_code)]
#[component]
pub fn ShortAnswerTextWidget(
    item: WidgetItem,
    answers: AnswerMap,
    on_change: EventHandler<AnswerChange>,
    #[props(default = false)] read_only: bool,
) -> Element {
    let q_num = item.question_numbers.first().copied().unwrap_or(1);
    let current_value = first_answer(&answers, q_num);

    rsx! {
        div { class: "widget-block widget-short-answer",
            div { class: "widget-question-header",
                span { class: "q-pill tabular-nums", "Q{q_num}" }
                p { class: "widget-prompt", "{item.prompt_template}" }
            }
            input {
                r#type: "text",
                class: "tactile-text-input",
                value: "{current_value}",
                placeholder: "Type your short answer...",
                aria_label: "Question {q_num} short answer",
                autocomplete: "off",
                spellcheck: "false",
                readonly: read_only,
                disabled: read_only,
                oninput: move |evt| {
                    on_change.call(AnswerChange {
                        question_number: q_num,
                        values: vec![evt.value()],
                    });
                },
            }
        }
    }
}

/// Renders `WidgetType::TfngSegmented` (`TRUE` / `FALSE` / `NOT GIVEN`).
#[allow(dead_code)]
#[component]
pub fn TfngSegmentedWidget(
    item: WidgetItem,
    answers: AnswerMap,
    on_change: EventHandler<AnswerChange>,
    #[props(default = false)] read_only: bool,
) -> Element {
    rsx! {
        SegmentedTriChoiceWidget {
            item,
            answers,
            choices: TFNG_CHOICES,
            on_change,
            read_only,
        }
    }
}

/// Renders `WidgetType::YnngSegmented` (`YES` / `NO` / `NOT GIVEN`).
#[allow(dead_code)]
#[component]
pub fn YnngSegmentedWidget(
    item: WidgetItem,
    answers: AnswerMap,
    on_change: EventHandler<AnswerChange>,
    #[props(default = false)] read_only: bool,
) -> Element {
    rsx! {
        SegmentedTriChoiceWidget {
            item,
            answers,
            choices: YNNG_CHOICES,
            on_change,
            read_only,
        }
    }
}

#[component]
fn SegmentedTriChoiceWidget(
    item: WidgetItem,
    answers: AnswerMap,
    choices: [(&'static str, &'static str); 3],
    on_change: EventHandler<AnswerChange>,
    read_only: bool,
) -> Element {
    let q_num = item.question_numbers.first().copied().unwrap_or(1);
    let selected = first_answer(&answers, q_num);

    rsx! {
        div { class: "widget-block widget-segmented",
            div { class: "widget-question-header",
                span { class: "q-pill tabular-nums", "Q{q_num}" }
                p { class: "widget-prompt", "{item.prompt_template}" }
            }
            div {
                class: "segmented-tri",
                role: "radiogroup",
                aria_label: "Question {q_num} choices",
                for (opt_key, opt_label) in choices {
                    {
                        let active = is_segmented_choice_selected(&selected, opt_key, opt_label);
                        let btn_class = if active {
                            "segmented-tri__btn segmented-tri__btn--active"
                        } else {
                            "segmented-tri__btn"
                        };
                        let label_owned = opt_label.to_string();

                        rsx! {
                            button {
                                key: "{q_num}-{opt_key}",
                                r#type: "button",
                                role: "radio",
                                aria_checked: if active { "true" } else { "false" },
                                class: "{btn_class}",
                                disabled: read_only,
                                onclick: move |_| {
                                    if !read_only {
                                        on_change.call(AnswerChange {
                                            question_number: q_num,
                                            values: vec![label_owned.clone()],
                                        });
                                    }
                                },
                                "{opt_label}"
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
    use shared::{Item, PublicItem};

    use super::*;

    #[test]
    fn parses_multiline_prompt_templates_with_inline_blanks() {
        let template =
            "The park\nArea: {{BLANK:0}} hectares\n\nWetland: lakes and a {{BLANK:1}}.";
        let lines = parse_prompt_lines(template);
        assert_eq!(lines.len(), 4);
        assert_eq!(lines[0], vec![PromptSegment::Text("The park".to_string())]);
        assert_eq!(
            lines[1],
            vec![
                PromptSegment::Text("Area: ".to_string()),
                PromptSegment::Blank { index: 0 },
                PromptSegment::Text(" hectares".to_string()),
            ]
        );
        assert!(lines[2].is_empty());
        assert_eq!(
            lines[3],
            vec![
                PromptSegment::Text("Wetland: lakes and a ".to_string()),
                PromptSegment::Blank { index: 1 },
                PromptSegment::Text(".".to_string()),
            ]
        );
    }

    #[test]
    fn preserves_malformed_or_unclosed_blank_tokens_as_text() {
        let lines = parse_prompt_lines("Check {{BLANK:abc}} and {{BLANK:2");
        assert_eq!(
            lines[0],
            vec![
                PromptSegment::Text("Check ".to_string()),
                PromptSegment::Text("{{BLANK:abc}}".to_string()),
                PromptSegment::Text(" and ".to_string()),
                PromptSegment::Text("{{BLANK:2".to_string()),
            ]
        );
    }

    #[test]
    fn matches_tfng_and_ynng_selections_by_label_or_option_key() {
        assert!(is_segmented_choice_selected("TRUE", "A", "TRUE"));
        assert!(is_segmented_choice_selected("a", "A", "TRUE"));
        assert!(is_segmented_choice_selected("not given", "C", "NOT GIVEN"));
        assert!(!is_segmented_choice_selected("FALSE", "A", "TRUE"));
        assert!(!is_segmented_choice_selected("", "A", "TRUE"));

        assert_eq!(TFNG_CHOICES.map(|c| c.1), ["TRUE", "FALSE", "NOT GIVEN"]);
        assert_eq!(YNNG_CHOICES.map(|c| c.1), ["YES", "NO", "NOT GIVEN"]);
    }

    #[test]
    fn converts_public_item_and_item_into_widget_item() {
        let item = Item {
            row_index: 333,
            question_numbers: vec![27],
            prompt_template: "Question 27".to_string(),
            accepted_answers: vec![vec!["C".to_string()]],
            mcq_options: None,
            raw_correct_answer: "C".to_string(),
            data_incomplete: Some(true),
            warning_message: Some("Options A-D missing".to_string()),
        };

        let public_item = PublicItem::from(&item);
        let from_public = WidgetItem::from(&public_item);
        let from_item = WidgetItem::from(&item);
        assert_eq!(from_public, from_item);
        assert!(from_public.data_incomplete);
        assert_eq!(
            from_public.warning_message.as_deref(),
            Some("Options A-D missing")
        );
    }
}

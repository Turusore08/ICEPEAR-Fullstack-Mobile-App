use dioxus::prelude::*;
use shared::{SharedOptionDisplayMode, DATA_INCOMPLETE_FALLBACK_OPTIONS};

use super::text_and_segmented::{parse_prompt_lines, PromptSegment};
use super::{first_answer, AnswerChange, AnswerMap, WidgetItem, WidgetOption};

const DEFAULT_INCOMPLETE_WARNING: &str =
    "Option text is missing in the source dataset. Select A–D using your printed Cambridge booklet.";

/// Builds fallback `A–D` options mandated by `DATA_SCHEMA.md` for `dataIncomplete` items.
pub fn fallback_abcd_options() -> Vec<WidgetOption> {
    DATA_INCOMPLETE_FALLBACK_OPTIONS
        .iter()
        .map(|&letter| WidgetOption {
            key: letter.to_string(),
            label: letter.to_string(),
        })
        .collect()
}

/// Resolves display options for an MCQ item, falling back to `A–D` when `data_incomplete`
/// is true or no options were supplied.
pub fn resolve_mcq_options(item: &WidgetItem) -> Vec<WidgetOption> {
    if item.data_incomplete {
        return fallback_abcd_options();
    }
    match &item.mcq_options {
        Some(opts) if !opts.is_empty() => opts.clone(),
        _ => fallback_abcd_options(),
    }
}

/// Formats a shared option according to `sharedOptionDisplayMode` without duplicating
/// identical key/label strings (e.g. `A` / `A`).
pub fn format_shared_option(
    opt: &WidgetOption,
    display_mode: Option<SharedOptionDisplayMode>,
) -> String {
    let key = opt.key.trim();
    let label = opt.label.trim();
    if key.is_empty()
        || key.eq_ignore_ascii_case(label)
        || matches!(display_mode, Some(SharedOptionDisplayMode::None))
    {
        return label.to_string();
    }
    format!("{key} — {label}")
}

/// Toggles an option key inside an unordered multi-select list while enforcing `max_selections`.
pub fn toggle_pair_selection(
    current: &[String],
    key: &str,
    max_selections: usize,
) -> Vec<String> {
    let mut next: Vec<String> = current
        .iter()
        .filter(|existing| !existing.trim().is_empty())
        .cloned()
        .collect();

    if let Some(pos) = next
        .iter()
        .position(|existing| existing.eq_ignore_ascii_case(key))
    {
        next.remove(pos);
        return next;
    }

    if next.len() < max_selections {
        next.push(key.to_string());
    }
    next
}

/// Formats a single or ranged question badge label (e.g. `"Q21–22"` or `"Q11"`).
pub fn format_question_range(question_numbers: &[u16]) -> String {
    match (question_numbers.first(), question_numbers.last()) {
        (Some(&first), Some(&last)) if first != last => format!("Q{first}–{last}"),
        (Some(&only), _) => format!("Q{only}"),
        _ => "Q?".to_string(),
    }
}

/// Renders `WidgetType::McqSingleRadio`, including the `dataIncomplete` warning banner
/// and `A–D` fallback buttons (`C18_T3_R_P3` Q27–30).
#[allow(dead_code)]
#[component]
pub fn McqSingleRadioWidget(
    item: WidgetItem,
    answers: AnswerMap,
    on_change: EventHandler<AnswerChange>,
    #[props(default = false)] read_only: bool,
) -> Element {
    let q_num = item.question_numbers.first().copied().unwrap_or(1);
    let selected = first_answer(&answers, q_num);
    let options = resolve_mcq_options(&item);
    let is_incomplete = item.data_incomplete;
    let warning_copy = item
        .warning_message
        .clone()
        .unwrap_or_else(|| DEFAULT_INCOMPLETE_WARNING.to_string());

    rsx! {
        div { class: "widget-block widget-mcq-single",
            div { class: "widget-question-header",
                span { class: "q-pill tabular-nums", "Q{q_num}" }
                p { class: "widget-prompt", "{item.prompt_template}" }
            }

            if is_incomplete {
                div {
                    class: "data-incomplete-banner",
                    role: "note",
                    svg {
                        class: "data-incomplete-banner__icon",
                        view_box: "0 0 24 24",
                        fill: "none",
                        stroke: "currentColor",
                        stroke_width: "2.2",
                        stroke_linecap: "round",
                        stroke_linejoin: "round",
                        "aria-hidden": "true",
                        path { d: "M10.29 3.86L1.82 18a2 2 0 0 0 1.71 3h16.94a2 2 0 0 0 1.71-3L13.71 3.86a2 2 0 0 0-3.42 0z" }
                        line { x1: "12", y1: "9", x2: "12", y2: "13" }
                        line { x1: "12", y1: "17", x2: "12.01", y2: "17" }
                    }
                    p { class: "data-incomplete-banner__text", "{warning_copy}" }
                }
                div {
                    class: "fallback-abcd-grid",
                    role: "radiogroup",
                    aria_label: "Question {q_num} fallback options A to D",
                    for opt in options {
                        {
                            let active = selected.trim().eq_ignore_ascii_case(&opt.key);
                            let btn_class = if active {
                                "fallback-abcd__btn fallback-abcd__btn--active"
                            } else {
                                "fallback-abcd__btn"
                            };
                            let key_owned = opt.key.clone();
                            rsx! {
                                button {
                                    key: "{q_num}-fb-{opt.key}",
                                    r#type: "button",
                                    role: "radio",
                                    aria_checked: if active { "true" } else { "false" },
                                    class: "{btn_class}",
                                    disabled: read_only,
                                    onclick: move |_| {
                                        if !read_only {
                                            on_change.call(AnswerChange {
                                                question_number: q_num,
                                                values: vec![key_owned.clone()],
                                            });
                                        }
                                    },
                                    "{opt.key}"
                                }
                            }
                        }
                    }
                }
            } else {
                div {
                    class: "choice-list",
                    role: "radiogroup",
                    aria_label: "Question {q_num} options",
                    for opt in options {
                        {
                            let active = selected.trim().eq_ignore_ascii_case(&opt.key)
                                || selected.trim().eq_ignore_ascii_case(&opt.label);
                            let row_class = if active {
                                "choice-row choice-row--active"
                            } else {
                                "choice-row"
                            };
                            let key_owned = opt.key.clone();
                            rsx! {
                                button {
                                    key: "{q_num}-opt-{opt.key}",
                                    r#type: "button",
                                    role: "radio",
                                    aria_checked: if active { "true" } else { "false" },
                                    class: "{row_class}",
                                    disabled: read_only,
                                    onclick: move |_| {
                                        if !read_only {
                                            on_change.call(AnswerChange {
                                                question_number: q_num,
                                                values: vec![key_owned.clone()],
                                            });
                                        }
                                    },
                                    span { class: "choice-row__key", "{opt.key}" }
                                    span { class: "choice-row__label", "{opt.label}" }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Renders `WidgetType::McqPairCheckbox` (unordered multi-select, e.g. "Choose TWO letters").
#[allow(dead_code)]
#[component]
pub fn McqPairCheckboxWidget(
    item: WidgetItem,
    shared_options: Vec<WidgetOption>,
    answers: AnswerMap,
    on_change: EventHandler<AnswerChange>,
    #[props(default = false)] read_only: bool,
) -> Element {
    let primary_q = item.question_numbers.first().copied().unwrap_or(1);
    let max_selections = item.question_numbers.len().max(2);
    let range_label = format_question_range(&item.question_numbers);

    // Collect selections whether stored under the first question number or split across the pair.
    let mut current_selected: Vec<String> = Vec::new();
    for &q_num in &item.question_numbers {
        if let Some(vals) = answers.get(&q_num) {
            for val in vals {
                if !val.trim().is_empty()
                    && !current_selected
                        .iter()
                        .any(|s| s.eq_ignore_ascii_case(val))
                {
                    current_selected.push(val.clone());
                }
            }
        }
    }

    let options = if !shared_options.is_empty() {
        shared_options
    } else {
        item.mcq_options.clone().unwrap_or_else(fallback_abcd_options)
    };
    let selected_count = current_selected.len();
    let count_class = if selected_count == max_selections {
        "pair-counter pair-counter--complete tabular-nums"
    } else {
        "pair-counter tabular-nums"
    };

    rsx! {
        div { class: "widget-block widget-mcq-pair",
            div { class: "widget-question-header widget-question-header--spread",
                div { class: "widget-question-header",
                    span { class: "q-pill tabular-nums", "{range_label}" }
                    p { class: "widget-prompt", "{item.prompt_template}" }
                }
                span { class: "{count_class}", "{selected_count} / {max_selections}" }
            }

            div {
                class: "choice-list",
                role: "group",
                aria_label: "Questions {range_label} multi-select options",
                for opt in options {
                    {
                        let checked = current_selected
                            .iter()
                            .any(|s| {
                                s.eq_ignore_ascii_case(&opt.key)
                                    || s.eq_ignore_ascii_case(&opt.label)
                            });
                        let at_limit = selected_count >= max_selections && !checked;
                        let row_class = if checked {
                            "choice-row choice-row--active"
                        } else {
                            "choice-row"
                        };
                        let key_owned = opt.key.clone();
                        let snapshot = current_selected.clone();

                        rsx! {
                            button {
                                key: "{primary_q}-pair-{opt.key}",
                                r#type: "button",
                                role: "checkbox",
                                aria_checked: if checked { "true" } else { "false" },
                                class: "{row_class}",
                                disabled: read_only || at_limit,
                                onclick: move |_| {
                                    if !read_only {
                                        let next = toggle_pair_selection(
                                            &snapshot,
                                            &key_owned,
                                            max_selections,
                                        );
                                        on_change.call(AnswerChange {
                                            question_number: primary_q,
                                            values: next,
                                        });
                                    }
                                },
                                span { class: "choice-row__check",
                                    if checked {
                                        svg {
                                            width: "14",
                                            height: "14",
                                            view_box: "0 0 24 24",
                                            fill: "none",
                                            stroke: "currentColor",
                                            stroke_width: "3",
                                            stroke_linecap: "round",
                                            stroke_linejoin: "round",
                                            "aria-hidden": "true",
                                            path { d: "M20 6L9 17l-5-5" }
                                        }
                                    }
                                }
                                span { class: "choice-row__key", "{opt.key}" }
                                span { class: "choice-row__label", "{opt.label}" }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Renders `WidgetType::MatchingDropdown` using `shared_options` and `display_mode`.
#[allow(dead_code)]
#[component]
pub fn MatchingDropdownWidget(
    item: WidgetItem,
    shared_options: Vec<WidgetOption>,
    #[props(optional)] display_mode: Option<SharedOptionDisplayMode>,
    answers: AnswerMap,
    on_change: EventHandler<AnswerChange>,
    #[props(default = false)] read_only: bool,
) -> Element {
    let q_num = item.question_numbers.first().copied().unwrap_or(1);
    let selected = first_answer(&answers, q_num);

    rsx! {
        div { class: "widget-block widget-matching",
            div { class: "widget-question-header",
                span { class: "q-pill tabular-nums", "Q{q_num}" }
                p { class: "widget-prompt", "{item.prompt_template}" }
            }
            div { class: "select-wrap",
                select {
                    class: "tactile-select",
                    aria_label: "Question {q_num} matching choice",
                    value: "{selected}",
                    disabled: read_only,
                    onchange: move |evt| {
                        let val = evt.value();
                        let values = if val.is_empty() { vec![] } else { vec![val] };
                        on_change.call(AnswerChange {
                            question_number: q_num,
                            values,
                        });
                    },
                    option { value: "", "Select an option..." }
                    for opt in shared_options {
                        {
                            let display_text = format_shared_option(&opt, display_mode);
                            let is_selected = selected.trim().eq_ignore_ascii_case(&opt.key)
                                || selected.trim().eq_ignore_ascii_case(&opt.label);
                            rsx! {
                                option {
                                    key: "{q_num}-match-{opt.key}",
                                    value: "{opt.key}",
                                    selected: is_selected,
                                    "{display_text}"
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Renders `WidgetType::FillInWordBankSelect` with a shared word-bank chip box and
/// inline `{{BLANK:n}}` dropdown selectors.
#[allow(dead_code)]
#[component]
pub fn FillInWordBankSelectWidget(
    item: WidgetItem,
    shared_options: Vec<WidgetOption>,
    #[props(optional)] display_mode: Option<SharedOptionDisplayMode>,
    answers: AnswerMap,
    on_change: EventHandler<AnswerChange>,
    #[props(default = false)] read_only: bool,
) -> Element {
    let lines = parse_prompt_lines(&item.prompt_template);

    let used_keys: Vec<String> = item
        .question_numbers
        .iter()
        .map(|&q| first_answer(&answers, q))
        .filter(|val| !val.trim().is_empty())
        .collect();

    rsx! {
        div { class: "widget-block widget-word-bank",
            if !shared_options.is_empty() {
                div { class: "word-bank-box", aria_label: "Word bank options",
                    for opt in &shared_options {
                        {
                            let is_used = used_keys
                                .iter()
                                .any(|u| u.eq_ignore_ascii_case(&opt.key));
                            let chip_class = if is_used {
                                "word-bank-chip word-bank-chip--used"
                            } else {
                                "word-bank-chip"
                            };
                            let label = format_shared_option(opt, display_mode);
                            rsx! {
                                span {
                                    key: "wb-{opt.key}",
                                    class: "{chip_class}",
                                    "{label}"
                                }
                            }
                        }
                    }
                }
            }

            for (line_idx, segments) in lines.into_iter().enumerate() {
                if segments.is_empty() {
                    div { key: "wb-spacer-{line_idx}", class: "fill-inline__spacer" }
                } else {
                    p { key: "wb-line-{line_idx}", class: "fill-inline__line",
                        for (seg_idx, segment) in segments.into_iter().enumerate() {
                            match segment {
                                PromptSegment::Text(text) => rsx! {
                                    span { key: "wb-txt-{line_idx}-{seg_idx}", "{text}" }
                                },
                                PromptSegment::Blank { index } => {
                                    let q_num = item
                                        .question_numbers
                                        .get(index)
                                        .copied()
                                        .unwrap_or((index + 1) as u16);
                                    let current = first_answer(&answers, q_num);
                                    let blank_class = if current.trim().is_empty() {
                                        "inline-blank"
                                    } else {
                                        "inline-blank inline-blank--filled"
                                    };

                                    rsx! {
                                        span {
                                            key: "wb-blank-{line_idx}-{seg_idx}-{q_num}",
                                            class: "{blank_class}",
                                            span { class: "inline-blank__qnum tabular-nums",
                                                "{q_num}"
                                            }
                                            select {
                                                class: "inline-blank__select",
                                                aria_label: "Question {q_num} word bank choice",
                                                value: "{current}",
                                                disabled: read_only,
                                                onchange: move |evt| {
                                                    let val = evt.value();
                                                    let values = if val.is_empty() {
                                                        vec![]
                                                    } else {
                                                        vec![val]
                                                    };
                                                    on_change.call(AnswerChange {
                                                        question_number: q_num,
                                                        values,
                                                    });
                                                },
                                                option { value: "", "Choose..." }
                                                for opt in &shared_options {
                                                    {
                                                        let text = format_shared_option(
                                                            opt,
                                                            display_mode,
                                                        );
                                                        let selected = current
                                                            .trim()
                                                            .eq_ignore_ascii_case(&opt.key);
                                                        rsx! {
                                                            option {
                                                                key: "wb-opt-{q_num}-{opt.key}",
                                                                value: "{opt.key}",
                                                                selected,
                                                                "{text}"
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
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_fallback_abcd_for_data_incomplete_items() {
        let incomplete_item = WidgetItem {
            row_index: 333,
            question_numbers: vec![27],
            prompt_template: "the writer describes the lesson".to_string(),
            mcq_options: Some(vec![WidgetOption {
                key: "A".to_string(),
                label: "Option A (lihat lembar soal cetak)".to_string(),
            }]),
            data_incomplete: true,
            warning_message: Some("Teks opsi A–D tidak tersedia".to_string()),
        };

        let resolved = resolve_mcq_options(&incomplete_item);
        let keys: Vec<&str> = resolved.iter().map(|o| o.key.as_str()).collect();
        assert_eq!(keys, vec!["A", "B", "C", "D"]);
    }

    #[test]
    fn toggles_pair_checkbox_selections_with_limit_and_deselect() {
        let step1 = toggle_pair_selection(&[], "B", 2);
        assert_eq!(step1, vec!["B"]);

        let step2 = toggle_pair_selection(&step1, "E", 2);
        assert_eq!(step2, vec!["B", "E"]);

        // Third option is ignored once limit (2) is reached.
        let step3 = toggle_pair_selection(&step2, "A", 2);
        assert_eq!(step3, vec!["B", "E"]);

        // Tapping an already selected option removes it (case-insensitive).
        let step4 = toggle_pair_selection(&step3, "b", 2);
        assert_eq!(step4, vec!["E"]);
    }

    #[test]
    fn formats_shared_options_respecting_display_mode() {
        let opt = WidgetOption {
            key: "i".to_string(),
            label: "Historical context".to_string(),
        };
        assert_eq!(
            format_shared_option(&opt, Some(SharedOptionDisplayMode::Roman)),
            "i — Historical context"
        );
        assert_eq!(
            format_shared_option(&opt, Some(SharedOptionDisplayMode::None)),
            "Historical context"
        );

        let same_key_label = WidgetOption {
            key: "A".to_string(),
            label: "A".to_string(),
        };
        assert_eq!(
            format_shared_option(&same_key_label, Some(SharedOptionDisplayMode::Letters)),
            "A"
        );

        assert_eq!(format_question_range(&[21, 22]), "Q21–22");
        assert_eq!(format_question_range(&[11]), "Q11");
    }
}

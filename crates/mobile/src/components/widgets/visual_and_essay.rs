use dioxus::prelude::*;

use super::choice_and_matching::fallback_abcd_options;
use super::text_and_segmented::FillInInlineTextWidget;
use super::{first_answer, AnswerChange, AnswerMap, WidgetItem, WidgetOption};
use crate::components::{ProgressBar, ProgressVariant};

/// Minimum recommended word count for IELTS Academic Writing Task 1.
pub const WRITING_TASK_1_MIN_WORDS: usize = 150;

/// Minimum recommended word count for IELTS Academic Writing Task 2.
pub const WRITING_TASK_2_MIN_WORDS: usize = 250;

/// Minimum and maximum zoom levels (percentage) for [`ZoomableImageCard`].
pub const MIN_ZOOM_PERCENT: u16 = 100;
pub const MAX_ZOOM_PERCENT: u16 = 250;
pub const ZOOM_STEP_PERCENT: u16 = 50;

/// Counts whitespace-delimited words in an essay draft.
pub fn count_essay_words(text: &str) -> usize {
    text.split_whitespace().count()
}

/// Returns the IELTS Academic minimum word threshold (`150` for Task 1, `250` for Task 2).
pub const fn essay_min_words(task_number: u16) -> usize {
    if task_number == 1 {
        WRITING_TASK_1_MIN_WORDS
    } else {
        WRITING_TASK_2_MIN_WORDS
    }
}

/// Clamps image modal zoom percentage to `100..=250`.
pub const fn clamp_zoom_percent(zoom: u16) -> u16 {
    if zoom < MIN_ZOOM_PERCENT {
        MIN_ZOOM_PERCENT
    } else if zoom > MAX_ZOOM_PERCENT {
        MAX_ZOOM_PERCENT
    } else {
        zoom
    }
}

/// Resolves a dataset media path (`/api/media/<drive_id>?kind=audio|image`).
///
/// - When `media_base_url` is configured (signed into backend), routes through the backend proxy.
/// - When running standalone on mobile without a backend (`media_base_url == None`), resolves
///   directly to Google Drive CDN endpoints (`lh3.googleusercontent.com` for images and
///   `drive.usercontent.google.com` with HTTP 206 byte-range support for audio).
pub fn resolve_media_url(path: &str, media_base_url: Option<&str>) -> String {
    if path.starts_with("http://") || path.starts_with("https://") {
        return path.to_string();
    }
    match media_base_url {
        Some(base) if !base.trim().is_empty() => {
            let trimmed_base = base.trim_end_matches('/');
            let normalized_path = if path.starts_with('/') {
                path.to_string()
            } else {
                format!("/{path}")
            };
            format!("{trimmed_base}{normalized_path}")
        }
        _ => resolve_standalone_drive_url(path).unwrap_or_else(|| path.to_string()),
    }
}

/// Maps `/api/media/<drive_id>?kind=audio|image` directly to a public Google Drive URL
/// so standalone Android APKs stream audio and display images without running the backend.
fn resolve_standalone_drive_url(path: &str) -> Option<String> {
    let trimmed = path.trim();
    let without_prefix = trimmed
        .strip_prefix("/api/media/")
        .or_else(|| trimmed.strip_prefix("api/media/"))?;
    let (raw_id, raw_query) = match without_prefix.split_once('?') {
        Some((id, query)) => (id, query),
        None => (without_prefix, ""),
    };
    let drive_id = raw_id.trim();
    if drive_id.is_empty()
        || !drive_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return None;
    }

    let is_audio = raw_query
        .split('&')
        .any(|pair| pair.eq_ignore_ascii_case("kind=audio"));
    if is_audio {
        Some(format!(
            "https://drive.usercontent.google.com/download?id={drive_id}&export=download"
        ))
    } else {
        Some(format!("https://lh3.googleusercontent.com/d/{drive_id}"))
    }
}

/// Tactile visual stimulus card with tap-to-zoom modal and pinch/step zoom controls.
#[allow(dead_code)]
#[component]
pub fn ZoomableImageCard(
    image_url: String,
    caption: String,
    #[props(optional)] media_base_url: Option<String>,
) -> Element {
    let mut is_open = use_signal(|| false);
    let mut zoom_percent = use_signal(|| MIN_ZOOM_PERCENT);

    let resolved_src = resolve_media_url(&image_url, media_base_url.as_deref());
    let zoom_val = zoom_percent();

    rsx! {
        div { class: "media-stimulus-card",
            div { class: "media-stimulus-card__header",
                span { class: "media-stimulus-card__caption", "{caption}" }
                button {
                    r#type: "button",
                    class: "media-zoom-btn",
                    aria_label: "Zoom image",
                    onclick: move |_| {
                        zoom_percent.set(MIN_ZOOM_PERCENT);
                        is_open.set(true);
                    },
                    svg {
                        width: "16",
                        height: "16",
                        view_box: "0 0 24 24",
                        fill: "none",
                        stroke: "currentColor",
                        stroke_width: "2.2",
                        stroke_linecap: "round",
                        stroke_linejoin: "round",
                        "aria-hidden": "true",
                        circle { cx: "11", cy: "11", r: "8" }
                        line { x1: "21", y1: "21", x2: "16.65", y2: "16.65" }
                        line { x1: "11", y1: "8", x2: "11", y2: "14" }
                        line { x1: "8", y1: "11", x2: "14", y2: "11" }
                    }
                    span { "Zoom" }
                }
            }
            button {
                r#type: "button",
                class: "media-stimulus-card__preview",
                aria_label: "Open zoomed view of {caption}",
                onclick: move |_| {
                    zoom_percent.set(MIN_ZOOM_PERCENT);
                    is_open.set(true);
                },
                img {
                    class: "media-stimulus-card__img",
                    src: "{resolved_src}",
                    alt: "{caption}",
                    loading: "lazy",
                }
            }

            if is_open() {
                div {
                    class: "zoom-modal-backdrop",
                    role: "dialog",
                    aria_modal: "true",
                    aria_label: "{caption} zoom viewer",
                    div { class: "zoom-modal__bar",
                        div { class: "zoom-modal__controls",
                            button {
                                r#type: "button",
                                class: "zoom-modal__btn",
                                aria_label: "Zoom out",
                                disabled: zoom_val <= MIN_ZOOM_PERCENT,
                                onclick: move |_| {
                                    let next = zoom_percent().saturating_sub(ZOOM_STEP_PERCENT);
                                    zoom_percent.set(clamp_zoom_percent(next));
                                },
                                "−"
                            }
                            span { class: "zoom-modal__readout tabular-nums", "{zoom_val}%" }
                            button {
                                r#type: "button",
                                class: "zoom-modal__btn",
                                aria_label: "Zoom in",
                                disabled: zoom_val >= MAX_ZOOM_PERCENT,
                                onclick: move |_| {
                                    let next = zoom_percent().saturating_add(ZOOM_STEP_PERCENT);
                                    zoom_percent.set(clamp_zoom_percent(next));
                                },
                                "+"
                            }
                        }
                        button {
                            r#type: "button",
                            class: "zoom-modal__close",
                            aria_label: "Close zoomed image",
                            onclick: move |_| is_open.set(false),
                            "Done"
                        }
                    }
                    div { class: "zoom-modal__stage",
                        img {
                            class: "zoom-modal__img",
                            src: "{resolved_src}",
                            alt: "{caption}",
                            style: "width: {zoom_val}%;",
                        }
                    }
                }
            }
        }
    }
}

/// Renders `WidgetType::MapLabeling` as a tactile letter-pill selector per landmark.
#[allow(dead_code)]
#[component]
pub fn MapLabelingWidget(
    item: WidgetItem,
    shared_options: Vec<WidgetOption>,
    answers: AnswerMap,
    on_change: EventHandler<AnswerChange>,
    #[props(default = false)] read_only: bool,
) -> Element {
    let q_num = item.question_numbers.first().copied().unwrap_or(1);
    let selected = first_answer(&answers, q_num);
    let options = if !shared_options.is_empty() {
        shared_options
    } else {
        fallback_abcd_options()
    };

    rsx! {
        div { class: "widget-block widget-map-labeling",
            div { class: "widget-question-header",
                span { class: "q-pill tabular-nums", "Q{q_num}" }
                p { class: "widget-prompt", "{item.prompt_template}" }
            }
            div {
                class: "map-letter-grid",
                role: "radiogroup",
                aria_label: "Question {q_num} map label",
                for opt in options {
                    {
                        let active = selected.trim().eq_ignore_ascii_case(&opt.key);
                        let btn_class = if active {
                            "map-letter-btn map-letter-btn--active"
                        } else {
                            "map-letter-btn"
                        };
                        let key_owned = opt.key.clone();
                        rsx! {
                            button {
                                key: "{q_num}-map-{opt.key}",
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
        }
    }
}

/// Renders `WidgetType::DiagramDotFillIn` with inline diagram callout inputs.
#[allow(dead_code)]
#[component]
pub fn DiagramDotFillInWidget(
    item: WidgetItem,
    answers: AnswerMap,
    on_change: EventHandler<AnswerChange>,
    #[props(default = false)] read_only: bool,
) -> Element {
    rsx! {
        div { class: "widget-diagram-callout",
            FillInInlineTextWidget {
                item,
                answers,
                on_change,
                read_only,
            }
        }
    }
}

/// Renders `WidgetType::EssayEditor` with live word count and 150/250-word target meter.
#[allow(dead_code)]
#[component]
pub fn EssayEditorWidget(
    item: WidgetItem,
    answers: AnswerMap,
    on_change: EventHandler<AnswerChange>,
    #[props(default = false)] read_only: bool,
) -> Element {
    let task_num = item.question_numbers.first().copied().unwrap_or(1);
    let min_words = essay_min_words(task_num);
    let essay_text = first_answer(&answers, task_num);
    let word_count = count_essay_words(&essay_text);
    let meets_target = word_count >= min_words;
    let progress_pct = ((word_count as f32) / (min_words as f32) * 100.0).clamp(0.0, 100.0);
    let remaining = min_words.saturating_sub(word_count);

    let status_class = if meets_target {
        "essay-status essay-status--ready tabular-nums"
    } else {
        "essay-status tabular-nums"
    };
    let status_copy = if meets_target {
        format!("{word_count} / {min_words} words · Minimum met")
    } else {
        format!("{word_count} / {min_words} words · {remaining} to go")
    };

    rsx! {
        div { class: "widget-block widget-essay-editor",
            div { class: "essay-prompt-box",
                span { class: "q-pill tabular-nums", "Task {task_num}" }
                p { class: "essay-prompt-text", "{item.prompt_template}" }
            }

            textarea {
                class: "essay-textarea",
                value: "{essay_text}",
                placeholder: "Write your IELTS Academic Task {task_num} response here...",
                aria_label: "Writing Task {task_num} essay editor",
                rows: "10",
                readonly: read_only,
                disabled: read_only,
                oninput: move |evt| {
                    on_change.call(AnswerChange {
                        question_number: task_num,
                        values: vec![evt.value()],
                    });
                },
            }

            div { class: "essay-meter",
                div { class: "essay-meter__row",
                    span { class: "{status_class}", "{status_copy}" }
                    span { class: "essay-min-note tabular-nums", "Min {min_words} words" }
                }
                ProgressBar {
                    value: progress_pct,
                    variant: if meets_target {
                        ProgressVariant::AmberHighBand
                    } else {
                        ProgressVariant::Glacier
                    },
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_essay_words_and_resolves_task_minimums() {
        assert_eq!(count_essay_words(""), 0);
        assert_eq!(count_essay_words("   \n\t  "), 0);
        assert_eq!(
            count_essay_words("The chart illustrates   participation\nacross five activities."),
            7
        );

        assert_eq!(essay_min_words(1), 150);
        assert_eq!(essay_min_words(2), 250);
    }

    #[test]
    fn clamps_zoom_and_resolves_media_urls() {
        assert_eq!(clamp_zoom_percent(50), 100);
        assert_eq!(clamp_zoom_percent(150), 150);
        assert_eq!(clamp_zoom_percent(400), 250);

        assert_eq!(
            resolve_media_url("/api/media/1WLOd0vA7c3xQxsXtiZBN2gxz4hV84FlG?kind=image", None),
            "https://lh3.googleusercontent.com/d/1WLOd0vA7c3xQxsXtiZBN2gxz4hV84FlG"
        );
        assert_eq!(
            resolve_media_url("/api/media/1Kmj9yXenFxxBtA8zWc-VWVVEE8mPrHdV?kind=audio", None),
            "https://drive.usercontent.google.com/download?id=1Kmj9yXenFxxBtA8zWc-VWVVEE8mPrHdV&export=download"
        );
        assert_eq!(
            resolve_media_url(
                "/api/media/abc?kind=image",
                Some("http://10.0.2.2:8080/")
            ),
            "http://10.0.2.2:8080/api/media/abc?kind=image"
        );
        assert_eq!(
            resolve_media_url("https://cdn.example.com/map.png", Some("http://localhost:8080")),
            "https://cdn.example.com/map.png"
        );
    }
}

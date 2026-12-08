use dioxus::prelude::*;
use nlp_scorer::{generate_writing_pdf_bytes, WritingPdfDocument, WritingPdfImage};
use shared::{
    Domain, MascotState, PublicSection, PublicSuite, WidgetType, WritingSubmitRequest,
};

use crate::api::{save_exported_pdf, ApiClient, StoredSession};
use crate::components::audio_player::format_mm_ss;
use crate::components::widgets::{
    count_essay_words, essay_min_words, resolve_media_url, AnswerChange, AnswerMap,
    EssayEditorWidget, WidgetGroup, WidgetItem, ZoomableImageCard,
};
use crate::components::{
    BandBadge, BandBadgeVariant, ButtonVariant, Card, CardVariant, FeedbackBanner, FeedbackKind,
    MascotView, TactileButton,
};

/// Recommended IELTS Academic Writing duration in seconds (`20m` for Task 1, `40m` for Task 2).
pub const fn recommended_duration_secs(task_number: u8) -> u32 {
    if task_number == 1 {
        20 * 60
    } else {
        40 * 60
    }
}

/// `PartialEq`-enabled view model for one IELTS Academic Writing task (`Task 1` or `Task 2`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WritingTaskView {
    pub section_code: String,
    pub task_number: u8,
    pub title: String,
    pub instruction_text: String,
    pub prompt_text: String,
    pub passage_text: Option<String>,
    pub image_url: Option<String>,
    pub min_words: usize,
    pub recommended_secs: u32,
    pub item: WidgetItem,
}

impl From<&PublicSection> for WritingTaskView {
    fn from(section: &PublicSection) -> Self {
        let task_number = section.part_or_passage_number.clamp(1, 2) as u8;
        let first_group = section.groups.first();
        let first_item = first_group.and_then(|g| g.items.first());

        let prompt_text = first_item
            .map(|it| it.prompt_template.clone())
            .unwrap_or_else(|| section.title.clone());
        let passage_text = Some(section.passage_text.trim().to_string())
            .filter(|text| !text.is_empty());
        let image_url = first_group.and_then(|g| g.image_url.clone());
        let instruction_text = first_group
            .map(|g| g.instruction_text.clone())
            .unwrap_or_default();
        let item = first_item.map(WidgetItem::from).unwrap_or(WidgetItem {
            row_index: u32::from(task_number),
            question_numbers: vec![u16::from(task_number)],
            prompt_template: prompt_text.clone(),
            mcq_options: None,
            data_incomplete: false,
            warning_message: None,
        });

        Self {
            section_code: section.code.clone(),
            task_number,
            title: section.title.clone(),
            instruction_text,
            prompt_text,
            passage_text,
            image_url,
            min_words: essay_min_words(u16::from(task_number)),
            recommended_secs: recommended_duration_secs(task_number),
            item,
        }
    }
}

/// Extracts Writing task view models from a loaded [`PublicSuite`].
pub fn writing_tasks_from_suite(suite: &PublicSuite) -> Vec<WritingTaskView> {
    suite.sections.iter().map(WritingTaskView::from).collect()
}

/// Summary of an exported A4 Writing PDF ready to send to an AI or human mentor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdfExportReceipt {
    pub section_code: String,
    pub task_number: u8,
    pub word_count: usize,
    pub min_words: usize,
    pub saved_path: String,
    pub size_bytes: usize,
    pub synced_to_backend: bool,
    pub included_image: bool,
}

/// Current stage of the Writing practice and PDF export workflow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WritingPhase {
    Drafting,
    Exporting,
    Exported(PdfExportReceipt),
}

/// Builds offline Writing tasks for `test_key`, explicitly preserving the `C18_T1_W`
/// single-task suite edge case (only `C18_T1_W_T1`, no Task 2).
pub fn fallback_writing_tasks(test_key: &str) -> Vec<WritingTaskView> {
    let task1_prompt = concat!(
        "The chart below gives information on the numbers of participants for different ",
        "activities at one social centre in Melbourne, Australia for the period 2000 to 2020.\n",
        "Summarise the information by selecting and reporting the main features, and make ",
        "comparisons where relevant."
    )
    .to_string();

    let task1 = WritingTaskView {
        section_code: format!("{test_key}_T1"),
        task_number: 1,
        title: "Academic Writing Task 1".to_string(),
        instruction_text:
            "You should spend about 20 minutes on this task. Write at least 150 words.".to_string(),
        prompt_text: task1_prompt.clone(),
        passage_text: None,
        image_url: Some("/api/media/1WLOd0vA7c3xQxsXtiZBN2gxz4hV84FlG?kind=image".to_string()),
        min_words: essay_min_words(1),
        recommended_secs: recommended_duration_secs(1),
        item: WidgetItem {
            row_index: 1,
            question_numbers: vec![1],
            prompt_template: task1_prompt,
            mcq_options: None,
            data_incomplete: false,
            warning_message: None,
        },
    };

    // Documented dataset edge case: C18_T1_W only contains Task 1 (`C18_T1_W_T1`).
    if test_key == "C18_T1_W" {
        return vec![task1];
    }

    let task2_prompt = concat!(
        "Some people think that competition at work, at school and in daily life is a good ",
        "thing. Others believe that we should try to cooperate more, rather than competing ",
        "against each other.\n",
        "Discuss both these views and give your own opinion."
    )
    .to_string();

    let task2 = WritingTaskView {
        section_code: format!("{test_key}_T2"),
        task_number: 2,
        title: "Academic Writing Task 2".to_string(),
        instruction_text:
            "You should spend about 40 minutes on this task. Write at least 250 words.".to_string(),
        prompt_text: task2_prompt.clone(),
        passage_text: None,
        image_url: None,
        min_words: essay_min_words(2),
        recommended_secs: recommended_duration_secs(2),
        item: WidgetItem {
            row_index: 2,
            question_numbers: vec![2],
            prompt_template: task2_prompt,
            mcq_options: None,
            data_incomplete: false,
            warning_message: None,
        },
    };

    vec![task1, task2]
}

/// Generates an A4 PDF locally for standalone Writing exports (including optional stimulus image).
pub fn build_local_writing_pdf(
    test_key: &str,
    task: &WritingTaskView,
    essay_text: &str,
    target_band: Option<f32>,
    image: Option<WritingPdfImage>,
) -> Result<Vec<u8>, String> {
    let doc = WritingPdfDocument {
        test_key: test_key.to_string(),
        section_code: task.section_code.clone(),
        task_number: task.task_number,
        exported_at: "Standalone Export".to_string(),
        target_band,
        prompt_text: task.prompt_text.clone(),
        passage_text: task.passage_text.clone(),
        essay_text: essay_text.to_string(),
        image,
    };
    generate_writing_pdf_bytes(&doc).map_err(|e| e.to_string())
}

/// Loads a task's visual stimulus image bytes directly from the offline APK bundle first,
/// falling back to HTTP only if connected to a backend or remote URL.
async fn fetch_stimulus_image_for_pdf(
    task: &WritingTaskView,
    media_base_url: Option<&str>,
) -> Option<WritingPdfImage> {
    let raw_url = task.image_url.as_deref()?;
    let caption = Some(format!("Task {} Visual Stimulus", task.task_number));

    // 1. Offline-first: read directly from APK bundled assets with zero internet required.
    if let Some((drive_id, false)) = crate::offline_media::parse_dataset_media_ref(raw_url) {
        if let Some(bytes) = crate::offline_media::read_offline_image_bytes(&drive_id).await {
            return Some(WritingPdfImage { bytes, caption });
        }
    }

    // 2. Optional remote fallback if connected to a backend or explicit HTTP URL.
    let resolved = resolve_media_url(raw_url, media_base_url);
    if !resolved.starts_with("http://") && !resolved.starts_with("https://") {
        return None;
    }
    let response = reqwest::get(&resolved).await.ok()?;
    if !response.status().is_success() {
        return None;
    }
    let bytes = response.bytes().await.ok()?.to_vec();
    if bytes.is_empty() {
        return None;
    }
    Some(WritingPdfImage { bytes, caption })
}

/// IELTS Academic Writing practice & A4 PDF Export screen (for AI / mentor review).
#[component]
pub fn WritingScreen(
    test_key: String,
    #[props(optional)] tasks_override: Option<Vec<WritingTaskView>>,
    #[props(optional)] session: Option<StoredSession>,
    #[props(optional)] media_base_url: Option<String>,
    on_back: EventHandler<()>,
    on_finish: EventHandler<()>,
) -> Element {
    let tasks = tasks_override.unwrap_or_else(|| fallback_writing_tasks(&test_key));
    let mut active_task_idx = use_signal(|| 0usize);
    let mut phase = use_signal(|| WritingPhase::Drafting);
    let mut answers = use_signal(AnswerMap::new);
    let mut export_error = use_signal(|| Option::<String>::None);
    let mut timer_running = use_signal(|| false);
    let mut remaining_secs = use_signal(|| {
        tasks
            .first()
            .map(|t| t.recommended_secs)
            .unwrap_or_else(|| recommended_duration_secs(1))
    });

    // Live 1-second countdown tick while the Writing pace timer is running.
    use_effect(move || {
        if !timer_running() {
            return;
        }
        spawn(async move {
            while timer_running() {
                tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                if !timer_running() {
                    break;
                }
                let current = remaining_secs();
                if current <= 1 {
                    remaining_secs.set(0);
                    timer_running.set(false);
                    break;
                }
                remaining_secs.set(current - 1);
            }
        });
    });

    let safe_idx = active_task_idx().min(tasks.len().saturating_sub(1));
    let active_task = tasks.get(safe_idx).cloned();
    let is_single_task_suite = tasks.len() == 1;

    rsx! {
        section { class: "practice-screen writing-screen",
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

                div {
                    class: "writing-task-switcher",
                    role: "tablist",
                    aria_label: "Writing tasks",
                    for (idx, task) in tasks.iter().enumerate() {
                        {
                            let is_active = idx == safe_idx;
                            let rec_secs = task.recommended_secs;
                            let mins = rec_secs / 60;
                            rsx! {
                                button {
                                    key: "{task.section_code}",
                                    r#type: "button",
                                    role: "tab",
                                    aria_selected: if is_active { "true" } else { "false" },
                                    class: if is_active {
                                        "part-tab part-tab--active"
                                    } else {
                                        "part-tab"
                                    },
                                    onclick: move |_| {
                                        active_task_idx.set(idx);
                                        phase.set(WritingPhase::Drafting);
                                        export_error.set(None);
                                        timer_running.set(false);
                                        remaining_secs.set(rec_secs);
                                    },
                                    span { class: "part-tab__label", "Task {task.task_number}" }
                                    span { class: "part-tab__count tabular-nums",
                                        "{mins} min · {task.min_words}+ words"
                                    }
                                }
                            }
                        }
                    }
                    if is_single_task_suite {
                        div { class: "writing-single-task-note",
                            span { class: "writing-single-task-note__title", "Task 2 N/A" }
                            span { class: "writing-single-task-note__sub", "1-task suite" }
                        }
                    }
                }
            }

            if let Some(err) = export_error() {
                FeedbackBanner {
                    kind: FeedbackKind::Supportive,
                    title: "Export Notice".to_string(),
                    message: err,
                }
            }

            if let Some(task) = active_task {
                match phase() {
                    WritingPhase::Drafting => {
                        let current_answers = answers();
                        let draft_text = current_answers
                            .get(&u16::from(task.task_number))
                            .and_then(|vals| vals.first())
                            .cloned()
                            .unwrap_or_default();
                        let word_count = count_essay_words(&draft_text);
                        let task_for_export = task.clone();
                        let suite_key_for_export = test_key.clone();
                        let session_for_export = session.clone();
                        let rec_secs = task.recommended_secs;
                        let running = timer_running();
                        let secs_left = remaining_secs();

                        rsx! {
                            Card { variant: CardVariant::Tinted,
                                div { class: "writing-timer-bar",
                                    div { class: "writing-timer-bar__info",
                                        span { class: "writing-timer-bar__eyebrow",
                                            "Recommended Pace"
                                        }
                                        span { class: "writing-timer-bar__clock tabular-nums",
                                            "{format_mm_ss(secs_left)}"
                                        }
                                    }
                                    div { class: "writing-timer-bar__actions",
                                        button {
                                            r#type: "button",
                                            class: "timer-chip-btn",
                                            onclick: move |_| {
                                                let next = !timer_running();
                                                if next && remaining_secs() == 0 {
                                                    remaining_secs.set(rec_secs);
                                                }
                                                timer_running.set(next);
                                            },
                                            if running { "Pause" } else { "Start" }
                                        }
                                        button {
                                            r#type: "button",
                                            class: "timer-chip-btn",
                                            onclick: move |_| {
                                                timer_running.set(false);
                                                remaining_secs.set(rec_secs);
                                            },
                                            "Reset"
                                        }
                                    }
                                }
                            }

                            if let Some(img_url) = &task.image_url {
                                ZoomableImageCard {
                                    image_url: img_url.clone(),
                                    caption: format!("Task {} Visual Stimulus", task.task_number),
                                    media_base_url: media_base_url.clone(),
                                }
                            }

                            Card {
                                if !task.instruction_text.trim().is_empty() {
                                    p { class: "question-group__instruction",
                                        "{task.instruction_text}"
                                    }
                                }
                                EssayEditorWidget {
                                    item: task.item.clone(),
                                    answers: current_answers,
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

                            TactileButton {
                                variant: ButtonVariant::AmberCta,
                                full_width: true,
                                disabled: word_count == 0,
                                onclick: move |_| {
                                    timer_running.set(false);
                                    export_error.set(None);
                                    phase.set(WritingPhase::Exporting);

                                    let task_snap = task_for_export.clone();
                                    let key_snap = suite_key_for_export.clone();
                                    let sess_snap = session_for_export.clone();
                                    let media_base_snap = media_base_url.clone();
                                    let essay_snap = draft_text.clone();

                                    spawn(async move {
                                        let wc = count_essay_words(&essay_snap);
                                        let mut synced = false;
                                        let mut included_image;

                                        let pdf_result: Result<Vec<u8>, String> =
                                            if let Some(sess) = sess_snap {
                                                let client = ApiClient::new(sess.base_url);
                                                let req = WritingSubmitRequest {
                                                    test_key: key_snap.clone(),
                                                    section_code: task_snap.section_code.clone(),
                                                    task_number: task_snap.task_number,
                                                    essay_text: essay_snap.clone(),
                                                };
                                                match client
                                                    .submit_writing(&sess.access_token, &req)
                                                    .await
                                                {
                                                    Ok(saved) => {
                                                        synced = true;
                                                        included_image =
                                                            task_snap.image_url.is_some();
                                                        match client
                                                            .download_writing_pdf(
                                                                &sess.access_token,
                                                                &saved.pdf_url,
                                                            )
                                                            .await
                                                        {
                                                            Ok(bytes) => Ok(bytes),
                                                            Err(_) => {
                                                                let img =
                                                                    fetch_stimulus_image_for_pdf(
                                                                        &task_snap,
                                                                        media_base_snap.as_deref(),
                                                                    )
                                                                    .await;
                                                                included_image = img.is_some();
                                                                build_local_writing_pdf(
                                                                    &key_snap,
                                                                    &task_snap,
                                                                    &essay_snap,
                                                                    Some(sess.user.target_band),
                                                                    img,
                                                                )
                                                            }
                                                        }
                                                    }
                                                    Err(_) => {
                                                        let img = fetch_stimulus_image_for_pdf(
                                                            &task_snap,
                                                            media_base_snap.as_deref(),
                                                        )
                                                        .await;
                                                        included_image = img.is_some();
                                                        build_local_writing_pdf(
                                                            &key_snap,
                                                            &task_snap,
                                                            &essay_snap,
                                                            Some(sess.user.target_band),
                                                            img,
                                                        )
                                                    }
                                                }
                                            } else {
                                                let img = fetch_stimulus_image_for_pdf(
                                                    &task_snap,
                                                    media_base_snap.as_deref(),
                                                )
                                                .await;
                                                included_image = img.is_some();
                                                build_local_writing_pdf(
                                                    &key_snap,
                                                    &task_snap,
                                                    &essay_snap,
                                                    Some(8.0),
                                                    img,
                                                )
                                            };

                                        match pdf_result.and_then(|bytes| {
                                            let size_bytes = bytes.len();
                                            save_exported_pdf(&task_snap.section_code, &bytes)
                                                .map(|path| (path, size_bytes))
                                                .map_err(|e| e.to_string())
                                        }) {
                                            Ok((path, size_bytes)) => {
                                                phase.set(WritingPhase::Exported(PdfExportReceipt {
                                                    section_code: task_snap.section_code,
                                                    task_number: task_snap.task_number,
                                                    word_count: wc,
                                                    min_words: task_snap.min_words,
                                                    saved_path: path.display().to_string(),
                                                    size_bytes,
                                                    synced_to_backend: synced,
                                                    included_image,
                                                }));
                                            }
                                            Err(err) => {
                                                export_error.set(Some(err));
                                                phase.set(WritingPhase::Drafting);
                                            }
                                        }
                                    });
                                },
                                "Save & Export PDF for AI / Mentor"
                            }
                        }
                    }
                    WritingPhase::Exporting => rsx! {
                        Card { variant: CardVariant::Tinted,
                            div { class: "writing-loading-stage",
                                MascotView {
                                    state: MascotState::SupportiveThinking,
                                    size: 112,
                                    show_halo: true,
                                    caption: Some(
                                        "Formatting your A4 PDF with prompt, image & essay..."
                                            .to_string(),
                                    ),
                                }
                                h2 { class: "writing-loading__title",
                                    "Building Your IELTS Writing PDF"
                                }
                                ul { class: "rubric-checklist",
                                    li { class: "rubric-checklist__item",
                                        "1. Task Prompt & Reference Passage"
                                    }
                                    li { class: "rubric-checklist__item",
                                        "2. Task Visual Stimulus Image (when present)"
                                    }
                                    li { class: "rubric-checklist__item",
                                        "3. Candidate Essay Response & Word Count"
                                    }
                                    li { class: "rubric-checklist__item",
                                        "4. 4-Criterion Mentor / AI Grading Rubric Box"
                                    }
                                }
                            }
                        }
                    },
                    WritingPhase::Exported(receipt) => {
                        let kb = (receipt.size_bytes as f32) / 1024.0;
                        rsx! {
                            Card { variant: CardVariant::Navy,
                                div { class: "writing-score-hero",
                                    MascotView {
                                        state: MascotState::Celebration,
                                        size: 88,
                                        show_halo: true,
                                    }
                                    div { class: "writing-score-hero__copy",
                                        span { class: "writing-score-hero__eyebrow",
                                            "Task {receipt.task_number} · {receipt.word_count} / {receipt.min_words} words"
                                        }
                                        h2 { class: "writing-score-hero__band",
                                            "Writing PDF Saved!"
                                        }
                                        BandBadge {
                                            band: 8.0,
                                            label: Some(format!("{kb:.1} KB PDF · Target")),
                                            variant: BandBadgeVariant::HighScore,
                                        }
                                    }
                                }
                            }

                            FeedbackBanner {
                                kind: FeedbackKind::Correct,
                                title: if receipt.synced_to_backend {
                                    "Saved to Backend & Exported Locally".to_string()
                                } else {
                                    "Exported Locally (Offline Mode)".to_string()
                                },
                                message: "Attach this A4 PDF directly in Gemini, ChatGPT, or send it to your IELTS mentor for detailed Band feedback.".to_string(),
                            }

                            Card {
                                div { class: "pdf-receipt-details",
                                    div { class: "review-detail-row",
                                        span { class: "review-detail__label", "Section" }
                                        span { class: "review-detail__val", "{receipt.section_code}" }
                                    }
                                    div { class: "review-detail-row",
                                        span { class: "review-detail__label", "Visual Stimulus" }
                                        span { class: "review-detail__val",
                                            if receipt.included_image {
                                                "Embedded in PDF"
                                            } else {
                                                "Text prompt only"
                                            }
                                        }
                                    }
                                    div { class: "review-detail-row",
                                        span { class: "review-detail__label", "Saved PDF Path" }
                                        span { class: "review-detail__val review-detail__val--path",
                                            "{receipt.saved_path}"
                                        }
                                    }
                                }
                            }

                            div { class: "practice-footer__nav",
                                TactileButton {
                                    variant: ButtonVariant::Secondary,
                                    onclick: move |_| phase.set(WritingPhase::Drafting),
                                    "Revise Essay"
                                }
                                TactileButton {
                                    variant: ButtonVariant::AmberCta,
                                    onclick: move |_| on_finish.call(()),
                                    "Back to Catalog"
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Ensures `WritingScreen` can also render a `WidgetGroup` if passed directly.
#[allow(dead_code)]
pub fn writing_group_for_task(task: &WritingTaskView) -> WidgetGroup {
    WidgetGroup {
        group_id: format!("{}_G1", task.section_code),
        domain: Domain::Writing,
        question_start: u16::from(task.task_number),
        question_end: u16::from(task.task_number),
        widget_type: WidgetType::EssayEditor,
        group_title: Some(task.title.clone()),
        instruction_text: task.instruction_text.clone(),
        image_url: task.image_url.clone(),
        shared_options: Vec::new(),
        shared_option_display_mode: None,
        items: vec![task.item.clone()],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handles_c18_t1_w_single_task_suite_safely_and_two_task_suites_normally() {
        let c18_t1 = fallback_writing_tasks("C18_T1_W");
        assert_eq!(c18_t1.len(), 1);
        assert_eq!(c18_t1[0].section_code, "C18_T1_W_T1");
        assert_eq!(c18_t1[0].task_number, 1);
        assert_eq!(c18_t1[0].min_words, 150);
        assert_eq!(c18_t1[0].recommended_secs, 20 * 60);
        assert!(c18_t1[0].image_url.is_some());

        let c19_t1 = fallback_writing_tasks("C19_T1_W");
        assert_eq!(c19_t1.len(), 2);
        assert_eq!(c19_t1[1].task_number, 2);
        assert_eq!(c19_t1[1].min_words, 250);
        assert_eq!(c19_t1[1].recommended_secs, 40 * 60);
    }

    #[test]
    fn builds_valid_local_a4_pdf_bytes_for_offline_export() {
        let tasks = fallback_writing_tasks("C19_T1_W");
        let pdf = build_local_writing_pdf(
            "C19_T1_W",
            &tasks[0],
            "The line chart compares five social centre activities in Melbourne between 2000 and 2020.",
            Some(8.0),
            None,
        )
        .expect("local PDF should generate");
        assert!(pdf.starts_with(b"%PDF-1.7"));
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.contains("C19_T1_W_T1"));
        assert!(text.contains("Melbourne"));
    }
}

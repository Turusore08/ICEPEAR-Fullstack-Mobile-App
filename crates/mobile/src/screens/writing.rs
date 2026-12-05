use dioxus::prelude::*;
use shared::{
    Domain, MascotState, PublicSection, PublicSuite, WidgetType, WritingScores,
    WritingSubmissionResponse,
};

use crate::components::audio_player::format_mm_ss;
use crate::components::widgets::{
    count_essay_words, essay_min_words, AnswerChange, AnswerMap, EssayEditorWidget, WidgetGroup,
    WidgetItem, ZoomableImageCard,
};
use crate::components::{
    BandBadge, BandBadgeVariant, ButtonVariant, Card, CardVariant, FeedbackBanner, FeedbackKind,
    MascotView, ProgressBar, ProgressVariant, TactileButton,
};

/// Recommended IELTS Academic Writing duration in seconds (`20m` for Task 1, `40m` for Task 2).
pub const fn recommended_duration_secs(task_number: u8) -> u32 {
    if task_number == 1 {
        20 * 60
    } else {
        40 * 60
    }
}

/// Rounds a raw average IELTS band score to the nearest `0.5` step clamped to `0.0..=9.0`.
pub fn round_to_half_band(value: f32) -> f32 {
    ((value * 2.0).round() / 2.0).clamp(0.0, 9.0)
}

/// `PartialEq`-enabled view model for one IELTS Academic Writing task (`Task 1` or `Task 2`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WritingTaskView {
    pub section_code: String,
    pub task_number: u8,
    pub title: String,
    pub instruction_text: String,
    pub prompt_text: String,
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
            image_url,
            min_words: essay_min_words(u16::from(task_number)),
            recommended_secs: recommended_duration_secs(task_number),
            item,
        }
    }
}

/// Extracts Writing task view models from a loaded [`PublicSuite`].
#[allow(dead_code)]
pub fn writing_tasks_from_suite(suite: &PublicSuite) -> Vec<WritingTaskView> {
    suite.sections.iter().map(WritingTaskView::from).collect()
}

/// Evaluation payload displayed on the AI Band Score result screen (`05B`).
#[derive(Debug, Clone, PartialEq)]
pub struct WritingEvaluationView {
    pub task_number: u8,
    pub word_count: usize,
    pub scores: WritingScores,
    pub feedback: Vec<String>,
}

impl WritingEvaluationView {
    /// Converts a completed [`WritingSubmissionResponse`] from the backend API into a UI view.
    #[allow(dead_code)]
    pub fn from_submission(task_number: u8, resp: &WritingSubmissionResponse) -> Option<Self> {
        let scores = resp.scores.clone()?;
        Some(Self {
            task_number,
            word_count: resp.word_count,
            scores,
            feedback: resp.feedback.clone().unwrap_or_default(),
        })
    }
}

/// Current stage of the Writing practice and AI Band evaluation flow.
#[derive(Debug, Clone, PartialEq)]
pub enum WritingPhase {
    Drafting,
    Evaluating,
    Evaluated(WritingEvaluationView),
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
        instruction_text: "You should spend about 20 minutes on this task. Write at least 150 words."
            .to_string(),
        prompt_text: task1_prompt.clone(),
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
        instruction_text: "You should spend about 40 minutes on this task. Write at least 250 words."
            .to_string(),
        prompt_text: task2_prompt.clone(),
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

/// Computes a deterministic local preview score until `F20`/`F21` wire live `nlp-scorer` polling.
pub fn preview_writing_evaluation(task_number: u8, essay_text: &str) -> WritingEvaluationView {
    let word_count = count_essay_words(essay_text);
    let min_words = essay_min_words(u16::from(task_number));
    let paragraphs = essay_text
        .split('\n')
        .filter(|line| !line.trim().is_empty())
        .count();

    let task_score = if word_count >= min_words + 40 {
        8.0
    } else if word_count >= min_words {
        7.5
    } else if word_count >= min_words / 2 {
        6.0
    } else {
        5.0
    };
    let coherence_score = if paragraphs >= 3 && word_count >= min_words {
        7.5
    } else if paragraphs >= 2 {
        6.5
    } else {
        5.5
    };
    let lexical_score = if word_count >= min_words { 7.5 } else { 6.0 };
    let grammar_score = if word_count >= min_words { 7.0 } else { 6.0 };
    let overall_band =
        round_to_half_band((task_score + coherence_score + lexical_score + grammar_score) / 4.0);

    let mut feedback = Vec::new();
    if word_count < min_words {
        feedback.push(format!(
            "Word count is {word_count}/{min_words}. Expand key comparisons to avoid a length penalty."
        ));
    } else {
        feedback.push(format!(
            "Strong length compliance ({word_count} words meets the {min_words}-word target)."
        ));
    }
    if paragraphs < 3 {
        feedback.push(
            "Organize your response into clear introduction, overview, and body paragraphs for higher Coherence & Cohesion."
                .to_string(),
        );
    } else {
        feedback.push(
            "Clear paragraph structure supports smooth progression of ideas across the response."
                .to_string(),
        );
    }
    feedback.push(
        "Vary complex sentence structures and academic collocations to push Grammatical Range & Lexical Resource toward Band 8.0+."
            .to_string(),
    );

    WritingEvaluationView {
        task_number,
        word_count,
        scores: WritingScores {
            task_achievement_or_response: task_score,
            coherence_and_cohesion: coherence_score,
            lexical_resource: lexical_score,
            grammatical_range_and_accuracy: grammar_score,
            overall_band,
        },
        feedback,
    }
}

/// IELTS Academic Writing practice & AI Band Score evaluation screen (`04`, `05A`, `05B`).
#[component]
pub fn WritingScreen(
    test_key: String,
    #[props(optional)] tasks_override: Option<Vec<WritingTaskView>>,
    #[props(optional)] media_base_url: Option<String>,
    on_back: EventHandler<()>,
    on_finish: EventHandler<()>,
) -> Element {
    let tasks = tasks_override.unwrap_or_else(|| fallback_writing_tasks(&test_key));
    let mut active_task_idx = use_signal(|| 0usize);
    let mut phase = use_signal(|| WritingPhase::Drafting);
    let mut answers = use_signal(AnswerMap::new);
    let mut timer_running = use_signal(|| false);
    let mut remaining_secs = use_signal(|| {
        tasks
            .first()
            .map(|t| t.recommended_secs)
            .unwrap_or_else(|| recommended_duration_secs(1))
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
                        let task_num = task.task_number;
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
                                                timer_running.set(next);
                                                if next && remaining_secs() > 0 {
                                                    remaining_secs.set(
                                                        remaining_secs().saturating_sub(1),
                                                    );
                                                }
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
                                    phase.set(WritingPhase::Evaluating);
                                },
                                "Submit Task {task_num} for AI Band Score"
                            }
                        }
                    }
                    WritingPhase::Evaluating => {
                        let task_num = task.task_number;
                        let draft_snapshot = answers()
                            .get(&u16::from(task_num))
                            .and_then(|vals| vals.first())
                            .cloned()
                            .unwrap_or_default();

                        rsx! {
                            Card { variant: CardVariant::Tinted,
                                div { class: "writing-loading-stage",
                                    MascotView {
                                        state: MascotState::SupportiveThinking,
                                        size: 112,
                                        show_halo: true,
                                        caption: Some(
                                            "Reviewing your response across all 4 IELTS criteria..."
                                                .to_string(),
                                        ),
                                    }
                                    h2 { class: "writing-loading__title",
                                        "AI Band Evaluation in Progress"
                                    }
                                    ul { class: "rubric-checklist",
                                        li { class: "rubric-checklist__item",
                                            if task_num == 1 {
                                                "Task Achievement (TA)"
                                            } else {
                                                "Task Response (TR)"
                                            }
                                        }
                                        li { class: "rubric-checklist__item",
                                            "Coherence & Cohesion (CC)"
                                        }
                                        li { class: "rubric-checklist__item",
                                            "Lexical Resource (LR)"
                                        }
                                        li { class: "rubric-checklist__item",
                                            "Grammatical Range & Accuracy (GRA)"
                                        }
                                    }
                                }
                            }

                            TactileButton {
                                variant: ButtonVariant::AmberCta,
                                full_width: true,
                                onclick: move |_| {
                                    let eval = preview_writing_evaluation(task_num, &draft_snapshot);
                                    phase.set(WritingPhase::Evaluated(eval));
                                },
                                "View AI Band Score"
                            }
                            TactileButton {
                                variant: ButtonVariant::Secondary,
                                full_width: true,
                                onclick: move |_| phase.set(WritingPhase::Drafting),
                                "Back to Draft"
                            }
                        }
                    }
                    WritingPhase::Evaluated(eval) => {
                        let overall = eval.scores.overall_band;
                        let ta_label = if eval.task_number == 1 {
                            "Task Achievement (TA)"
                        } else {
                            "Task Response (TR)"
                        };
                        let criteria = [
                            (ta_label, eval.scores.task_achievement_or_response),
                            ("Coherence & Cohesion (CC)", eval.scores.coherence_and_cohesion),
                            ("Lexical Resource (LR)", eval.scores.lexical_resource),
                            (
                                "Grammatical Range & Accuracy (GRA)",
                                eval.scores.grammatical_range_and_accuracy,
                            ),
                        ];

                        rsx! {
                            Card { variant: CardVariant::Navy,
                                div { class: "writing-score-hero",
                                    MascotView {
                                        state: if overall >= 7.5 {
                                            MascotState::Celebration
                                        } else {
                                            MascotState::IdleWelcome
                                        },
                                        size: 88,
                                        show_halo: true,
                                    }
                                    div { class: "writing-score-hero__copy",
                                        span { class: "writing-score-hero__eyebrow",
                                            "Task {eval.task_number} · {eval.word_count} words"
                                        }
                                        h2 { class: "writing-score-hero__band tabular-nums",
                                            "Overall Band {overall:.1}"
                                        }
                                        BandBadge {
                                            band: overall,
                                            variant: BandBadgeVariant::for_band(overall),
                                        }
                                    }
                                }
                            }

                            Card {
                                div { class: "rubric-grid",
                                    h3 { class: "rubric-grid__title",
                                        "4-Criterion IELTS Rubric Breakdown"
                                    }
                                    for (criterion_label, score) in criteria {
                                        div {
                                            key: "{criterion_label}",
                                            class: "rubric-row",
                                            ProgressBar {
                                                value: (score / 9.0) * 100.0,
                                                variant: if score >= 8.0 {
                                                    ProgressVariant::AmberHighBand
                                                } else {
                                                    ProgressVariant::Glacier
                                                },
                                                label: criterion_label.to_string(),
                                                value_text: format!("{score:.1} / 9.0"),
                                            }
                                        }
                                    }
                                }
                            }

                            div { class: "writing-feedback-list",
                                for (idx, item_copy) in eval.feedback.iter().enumerate() {
                                    FeedbackBanner {
                                        key: "fb-{idx}",
                                        kind: if idx == 0 && overall >= 7.0 {
                                            FeedbackKind::Correct
                                        } else {
                                            FeedbackKind::Supportive
                                        },
                                        title: format!("Coaching Note {}", idx + 1),
                                        message: item_copy.clone(),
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
                                    "Save & Finish"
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
    fn evaluates_four_criteria_and_rounds_overall_band_to_half_steps() {
        assert_eq!(round_to_half_band(7.125), 7.0);
        assert_eq!(round_to_half_band(7.25), 7.5);
        assert_eq!(round_to_half_band(7.74), 7.5);
        assert_eq!(round_to_half_band(7.76), 8.0);

        let long_essay = format!(
            "{}\n\n{}\n\n{}",
            "word ".repeat(60),
            "analysis ".repeat(60),
            "comparison ".repeat(60),
        );
        let eval = preview_writing_evaluation(1, &long_essay);
        assert_eq!(eval.word_count, 180);
        assert!(eval.scores.overall_band >= 7.0);
        assert_eq!((eval.scores.overall_band * 2.0).fract(), 0.0);
        assert!(!eval.feedback.is_empty());

        let short_eval = preview_writing_evaluation(2, "Short draft text.");
        assert!(short_eval.scores.overall_band < eval.scores.overall_band);
        assert!(short_eval.feedback[0].contains("length penalty"));
    }
}

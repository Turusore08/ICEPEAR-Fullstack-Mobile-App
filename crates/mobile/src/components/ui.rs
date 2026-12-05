use dioxus::prelude::*;

/// Visual style variants for [`TactileButton`], aligned with `icon/GSM.md` (WCAG AA).
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ButtonVariant {
    #[default]
    Primary,
    Secondary,
    AmberCta,
}

impl ButtonVariant {
    const fn class_name(self) -> &'static str {
        match self {
            Self::Primary => "tactile-btn--primary",
            Self::Secondary => "tactile-btn--secondary",
            Self::AmberCta => "tactile-btn--amber",
        }
    }
}

/// Tactile 3D push button with >= 48px touch target and composite-only press depth.
#[component]
pub fn TactileButton(
    #[props(default)] variant: ButtonVariant,
    #[props(default = false)] full_width: bool,
    #[props(default = false)] disabled: bool,
    #[props(default)] button_type: String,
    #[props(optional)] onclick: Option<EventHandler<MouseEvent>>,
    children: Element,
) -> Element {
    let width_class = if full_width { " tactile-btn--full" } else { "" };
    let class = format!("tactile-btn {}{}", variant.class_name(), width_class);
    let btn_type = if button_type.is_empty() {
        "button"
    } else {
        button_type.as_str()
    };

    rsx! {
        button {
            r#type: "{btn_type}",
            class: "{class}",
            disabled: disabled,
            onclick: move |evt| {
                if !disabled {
                    if let Some(handler) = &onclick {
                        handler.call(evt);
                    }
                }
            },
            {children}
        }
    }
}

/// Surface variants for [`Card`].
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CardVariant {
    #[default]
    Default,
    Tinted,
    Navy,
}

impl CardVariant {
    const fn class_name(self) -> &'static str {
        match self {
            Self::Default => "",
            Self::Tinted => " ice-card--tinted",
            Self::Navy => " ice-card--navy",
        }
    }
}

/// Tactile rounded container card with 2px crisp border and 3px hard bottom elevation.
#[component]
pub fn Card(
    #[props(default)] variant: CardVariant,
    #[props(default = false)] interactive: bool,
    #[props(default = false)] selected: bool,
    #[props(optional)] onclick: Option<EventHandler<MouseEvent>>,
    children: Element,
) -> Element {
    let interactive_class = if interactive {
        " ice-card--interactive"
    } else {
        ""
    };
    let selected_class = if selected { " ice-card--selected" } else { "" };
    let class = format!(
        "ice-card{}{}{}",
        variant.class_name(),
        interactive_class,
        selected_class
    );

    if interactive {
        rsx! {
            div {
                class: "{class}",
                role: "button",
                tabindex: "0",
                onclick: move |evt| {
                    if let Some(handler) = &onclick {
                        handler.call(evt);
                    }
                },
                {children}
            }
        }
    } else {
        rsx! {
            div {
                class: "{class}",
                {children}
            }
        }
    }
}

/// Color variants for [`ProgressBar`].
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ProgressVariant {
    #[default]
    Glacier,
    AmberHighBand,
}

impl ProgressVariant {
    const fn fill_class(self) -> &'static str {
        match self {
            Self::Glacier => "progress-fill--glacier",
            Self::AmberHighBand => "progress-fill--amber",
        }
    }
}

/// Gamified progress bar with specular top highlight and clamped `0.0..=100.0` width.
#[component]
pub fn ProgressBar(
    value: f32,
    #[props(default)] variant: ProgressVariant,
    #[props(optional)] label: Option<String>,
    #[props(optional)] value_text: Option<String>,
) -> Element {
    let clamped = value.clamp(0.0, 100.0);
    let fill_class = format!("progress-fill {}", variant.fill_class());
    let aria_label = label.clone().unwrap_or_else(|| "Progress".to_string());

    rsx! {
        div { class: "progress-wrap",
            if label.is_some() || value_text.is_some() {
                div { class: "progress-meta",
                    span { {label.unwrap_or_default()} }
                    span { class: "tabular-nums", {value_text.unwrap_or_default()} }
                }
            }
            div {
                class: "progress-track",
                role: "progressbar",
                aria_label: "{aria_label}",
                aria_valuemin: "0",
                aria_valuemax: "100",
                aria_valuenow: "{clamped:.0}",
                div {
                    class: "{fill_class}",
                    style: "width: {clamped:.1}%;",
                }
            }
        }
    }
}

/// Style variants for [`BandBadge`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BandBadgeVariant {
    Standard,
    /// Amber Gold highlight (`#F59E0B` + Oxford Navy text) for IELTS Band 8.0+.
    HighScore,
    Target,
}

impl BandBadgeVariant {
    /// Selects `HighScore` (Amber Gold) automatically for Band >= 8.0 per `icon/GSM.md`.
    pub fn for_band(score: f32) -> Self {
        if score >= 8.0 {
            Self::HighScore
        } else {
            Self::Standard
        }
    }

    const fn class_name(self) -> &'static str {
        match self {
            Self::Standard => "band-badge--standard",
            Self::HighScore => "band-badge--high-score",
            Self::Target => "band-badge--target",
        }
    }
}

/// IELTS Band Score pill badge with tabular figures and Amber Gold 8.0+ celebration state.
#[component]
pub fn BandBadge(
    band: f32,
    #[props(optional)] label: Option<String>,
    #[props(optional)] variant: Option<BandBadgeVariant>,
) -> Element {
    let resolved_variant = variant.unwrap_or_else(|| BandBadgeVariant::for_band(band));
    let badge_label = label.unwrap_or_else(|| match resolved_variant {
        BandBadgeVariant::Target => "Target".to_string(),
        BandBadgeVariant::Standard | BandBadgeVariant::HighScore => "Band".to_string(),
    });
    let class = format!("band-badge {}", resolved_variant.class_name());

    rsx! {
        span { class: "{class}",
            if resolved_variant == BandBadgeVariant::HighScore {
                svg {
                    width: "14",
                    height: "14",
                    view_box: "0 0 24 24",
                    fill: "currentColor",
                    "aria-hidden": "true",
                    path {
                        d: concat!(
                            "M12 2l3.09 6.26L22 9.27l-5 4.87 ",
                            "1.18 6.88L12 17.77l-6.18 3.25 ",
                            "L7 14.14 2 9.27l6.91-1.01L12 2z"
                        ),
                    }
                }
            }
            span { "{badge_label}" }
            span { class: "band-badge__score", "{band:.1}" }
        }
    }
}

/// Semantic tone for [`FeedbackBanner`] (non-punitive IELTS coaching language).
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedbackKind {
    Correct,
    Supportive,
}

impl FeedbackKind {
    const fn class_name(self) -> &'static str {
        match self {
            Self::Correct => "feedback-banner--correct",
            Self::Supportive => "feedback-banner--supportive",
        }
    }
}

/// Tactile answer/coaching feedback banner with crisp vector icons (no harsh red error tones).
#[component]
pub fn FeedbackBanner(kind: FeedbackKind, title: String, message: String) -> Element {
    let class = format!("feedback-banner {}", kind.class_name());

    rsx! {
        div {
            class: "{class}",
            role: "status",
            aria_live: "polite",
            match kind {
                FeedbackKind::Correct => rsx! {
                    svg {
                        class: "feedback-banner__icon",
                        view_box: "0 0 24 24",
                        fill: "none",
                        stroke: "currentColor",
                        stroke_width: "2.25",
                        stroke_linecap: "round",
                        stroke_linejoin: "round",
                        "aria-hidden": "true",
                        circle { cx: "12", cy: "12", r: "10" }
                        path { d: "M9 12l2 2 4-4" }
                    }
                },
                FeedbackKind::Supportive => rsx! {
                    svg {
                        class: "feedback-banner__icon",
                        view_box: "0 0 24 24",
                        fill: "none",
                        stroke: "currentColor",
                        stroke_width: "2.25",
                        stroke_linecap: "round",
                        stroke_linejoin: "round",
                        "aria-hidden": "true",
                        circle { cx: "12", cy: "12", r: "10" }
                        path { d: "M12 16v-4" }
                        path { d: "M12 8h.01" }
                    }
                },
            }
            div { class: "feedback-banner__body",
                p { class: "feedback-banner__title", "{title}" }
                p { class: "feedback-banner__message", "{message}" }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selects_amber_gold_badge_for_band_8_and_above() {
        assert_eq!(BandBadgeVariant::for_band(7.5), BandBadgeVariant::Standard);
        assert_eq!(BandBadgeVariant::for_band(8.0), BandBadgeVariant::HighScore);
        assert_eq!(BandBadgeVariant::for_band(9.0), BandBadgeVariant::HighScore);
    }

    #[test]
    fn maps_primitive_variants_to_expected_css_classes() {
        assert_eq!(ButtonVariant::Primary.class_name(), "tactile-btn--primary");
        assert_eq!(
            ButtonVariant::Secondary.class_name(),
            "tactile-btn--secondary"
        );
        assert_eq!(ButtonVariant::AmberCta.class_name(), "tactile-btn--amber");

        assert_eq!(CardVariant::Default.class_name(), "");
        assert_eq!(CardVariant::Tinted.class_name(), " ice-card--tinted");
        assert_eq!(CardVariant::Navy.class_name(), " ice-card--navy");

        assert_eq!(
            ProgressVariant::Glacier.fill_class(),
            "progress-fill--glacier"
        );
        assert_eq!(
            ProgressVariant::AmberHighBand.fill_class(),
            "progress-fill--amber"
        );

        assert_eq!(
            FeedbackKind::Correct.class_name(),
            "feedback-banner--correct"
        );
        assert_eq!(
            FeedbackKind::Supportive.class_name(),
            "feedback-banner--supportive"
        );
    }
}

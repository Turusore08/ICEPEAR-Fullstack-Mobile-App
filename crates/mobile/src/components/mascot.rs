use dioxus::prelude::*;
use shared::MascotState;

/// Minimum render size mandated by `icon/GSM.md` (32x32 px).
pub const MIN_MASCOT_SIZE_PX: u32 = 32;

/// Sizes strictly below 48px render the head-only sprite so Boreas's round glasses stay crisp.
pub const HEAD_ONLY_THRESHOLD_PX: u32 = 48;

const IDLE_WELCOME_ASSET: Asset = asset!("/assets/mascot/idle_welcome.png");
const LISTENING_BASE_ASSET: Asset = asset!("/assets/mascot/listening_base.png");
const SUPPORTIVE_THINKING_ASSET: Asset = asset!("/assets/mascot/supportive_thinking.png");
const CELEBRATION_ASSET: Asset = asset!("/assets/mascot/celebration.png");
const HEAD_BADGE_ASSET: Asset = asset!("/assets/mascot/head_badge.png");

/// Clamps any requested mascot size to the `icon/GSM.md` 32px floor.
pub fn resolved_mascot_size(requested_px: u32) -> u32 {
    requested_px.max(MIN_MASCOT_SIZE_PX)
}

/// Returns `true` when the head-only sprite should be used (`< 48px` per `icon/GSM.md`).
pub fn uses_head_only(requested_px: u32) -> bool {
    resolved_mascot_size(requested_px) < HEAD_ONLY_THRESHOLD_PX
}

/// Computes `icon/GSM.md` mandatory clear space (>= 15% of mascot width, rounded up).
pub fn clear_space_px(requested_px: u32) -> u32 {
    let clamped = resolved_mascot_size(requested_px);
    ((clamped as f32) * 0.15).ceil() as u32
}

/// Maps each [`MascotState`] variant to its semantic CSS motion modifier class.
pub fn state_class_name(state: MascotState) -> &'static str {
    match state {
        MascotState::IdleWelcome => "mascot-state--idle",
        MascotState::Listening { is_playing: true } => "mascot-state--listening-active",
        MascotState::Listening { is_playing: false } => "mascot-state--listening-paused",
        MascotState::SpeakingPartner {
            is_ai_speaking: true,
        } => "mascot-state--speaking-active",
        MascotState::SpeakingPartner {
            is_ai_speaking: false,
        } => "mascot-state--speaking-idle",
        MascotState::Celebration => "mascot-state--celebration mascot-stage--celebration",
        MascotState::SupportiveThinking => "mascot-state--thinking",
    }
}

/// Returns accessible `alt` copy describing Boreas's current expression and activity.
pub fn state_alt_text(state: MascotState) -> &'static str {
    match state {
        MascotState::IdleWelcome => {
            "Boreas the polar bear waving warmly while holding an Oxford Navy notebook"
        }
        MascotState::Listening { is_playing: true } => {
            "Boreas wearing Glacier Blue headphones and nodding along to IELTS Listening audio"
        }
        MascotState::Listening { is_playing: false } => {
            "Boreas wearing Glacier Blue headphones, ready for IELTS Listening audio"
        }
        MascotState::SpeakingPartner {
            is_ai_speaking: true,
        } => "Boreas holding a microphone and speaking encouragingly",
        MascotState::SpeakingPartner {
            is_ai_speaking: false,
        } => "Boreas holding a microphone and listening attentively",
        MascotState::Celebration => {
            "Boreas jumping joyfully with Amber Gold sparkles to celebrate a high IELTS Band score"
        }
        MascotState::SupportiveThinking => {
            "Boreas tapping his chin thoughtfully with a calm, supportive expression"
        }
    }
}

/// Renders the official **Boreas / Pip** polar bear mascot across all 5 [`MascotState`] variants.
///
/// Enforces `icon/GSM.md` invariants:
/// - Minimum `32x32 px` render size (`head_badge.png` automatically used below `48px`)
/// - Clear space `>= 15%` around the character
/// - Round glasses & Oxford Navy sweater preserved from `icon/icon.jpeg`
/// - Drop-shadow & optional Ice Blue halo so Frost White fur never sits flat on white
/// - Full `@media (prefers-reduced-motion: reduce)` support via CSS
#[component]
pub fn MascotView(
    state: MascotState,
    #[props(default = 112)] size: u32,
    #[props(default = true)] show_halo: bool,
    #[props(optional)] caption: Option<String>,
) -> Element {
    let clamped_size = resolved_mascot_size(size);
    let head_only = uses_head_only(clamped_size);
    let clear_space = clear_space_px(clamped_size);

    let sprite = if head_only {
        HEAD_BADGE_ASSET
    } else {
        match state {
            MascotState::IdleWelcome | MascotState::SpeakingPartner { .. } => IDLE_WELCOME_ASSET,
            MascotState::Listening { .. } => LISTENING_BASE_ASSET,
            MascotState::Celebration => CELEBRATION_ASSET,
            MascotState::SupportiveThinking => SUPPORTIVE_THINKING_ASSET,
        }
    };

    let halo_class = if show_halo { " mascot-stage--halo" } else { "" };
    let head_class = if head_only { " mascot-stage--head" } else { "" };
    let stage_class = format!(
        "mascot-stage {}{}{}",
        state_class_name(state),
        halo_class,
        head_class
    );
    let stage_style = format!(
        "width: {clamped_size}px; height: {clamped_size}px; padding: {clear_space}px;"
    );
    let alt_text = state_alt_text(state);

    rsx! {
        div { class: "mascot-wrapper",
            div {
                class: "{stage_class}",
                style: "{stage_style}",
                div { class: "mascot-figure",
                    img {
                        class: "mascot-sprite",
                        src: sprite,
                        alt: "{alt_text}",
                        width: "{clamped_size}",
                        height: "{clamped_size}",
                    }
                    if !head_only {
                        MascotStateOverlay { state }
                    }
                }
            }
            if let Some(text) = caption {
                p { class: "mascot-caption", "{text}" }
            }
        }
    }
}

#[component]
fn MascotStateOverlay(state: MascotState) -> Element {
    match state {
        MascotState::IdleWelcome => rsx! {},
        MascotState::Listening { is_playing } => rsx! {
            svg {
                class: "mascot-overlay",
                view_box: "0 0 100 100",
                fill: "none",
                "aria-hidden": "true",
                // Glacier Blue headband arching above ears (leaves round glasses 100% clear)
                path {
                    d: "M27 28 C27 7, 73 7, 73 28",
                    stroke: "#38BDF8",
                    stroke_width: "4.5",
                    stroke_linecap: "round",
                }
                path {
                    d: "M27 28 C27 7, 73 7, 73 28",
                    stroke: "#1E3A8A",
                    stroke_width: "1.5",
                    stroke_linecap: "round",
                    opacity: "0.75",
                }
                // Left and right over-ear cups positioned on ears, clear of glasses
                rect {
                    x: "20",
                    y: "21",
                    width: "8",
                    height: "15",
                    rx: "4",
                    fill: "#38BDF8",
                    stroke: "#1E3A8A",
                    stroke_width: "2",
                }
                rect {
                    x: "72",
                    y: "21",
                    width: "8",
                    height: "15",
                    rx: "4",
                    fill: "#38BDF8",
                    stroke: "#1E3A8A",
                    stroke_width: "2",
                }
                if is_playing {
                    g { class: "mascot-wave",
                        path {
                            d: "M84 22 Q89 28 84 34",
                            stroke: "#38BDF8",
                            stroke_width: "2.4",
                            stroke_linecap: "round",
                        }
                        path {
                            d: "M89 19 Q96 28 89 37",
                            stroke: "#38BDF8",
                            stroke_width: "2.2",
                            stroke_linecap: "round",
                            opacity: "0.7",
                        }
                    }
                }
            }
        },
        MascotState::SpeakingPartner { is_ai_speaking } => rsx! {
            svg {
                class: "mascot-overlay",
                view_box: "0 0 100 100",
                fill: "none",
                "aria-hidden": "true",
                // Compact Glacier Blue studio microphone near Boreas's raised paw
                rect {
                    x: "77",
                    y: "35",
                    width: "9",
                    height: "14",
                    rx: "4.5",
                    fill: "#38BDF8",
                    stroke: "#1E3A8A",
                    stroke_width: "2",
                }
                line {
                    x1: "81.5",
                    y1: "49",
                    x2: "81.5",
                    y2: "58",
                    stroke: "#1E3A8A",
                    stroke_width: "2.5",
                    stroke_linecap: "round",
                }
                if is_ai_speaking {
                    g { class: "mascot-wave",
                        path {
                            d: "M89 36 Q94 42 89 48",
                            stroke: "#38BDF8",
                            stroke_width: "2.2",
                            stroke_linecap: "round",
                        }
                        path {
                            d: "M93 33 Q99 42 93 51",
                            stroke: "#F59E0B",
                            stroke_width: "2",
                            stroke_linecap: "round",
                        }
                    }
                }
            }
        },
        MascotState::Celebration => rsx! {
            svg {
                class: "mascot-overlay mascot-confetti",
                view_box: "0 0 100 100",
                fill: "none",
                "aria-hidden": "true",
                // Amber Gold (#F59E0B) sparkles and confetti around celebrating Boreas
                path {
                    d: "M15 16 L17.5 21 L22.5 23.5 L17.5 26 L15 31 L12.5 26 L7.5 23.5 L12.5 21 Z",
                    fill: "#F59E0B",
                }
                path {
                    d: "M85 8 L87 12 L91 14 L87 16 L85 20 L83 16 L79 14 L83 12 Z",
                    fill: "#F59E0B",
                }
                circle { cx: "28", cy: "10", r: "2.8", fill: "#38BDF8" }
                circle { cx: "72", cy: "7", r: "2.6", fill: "#F59E0B" }
                rect {
                    x: "88",
                    y: "44",
                    width: "5",
                    height: "3",
                    rx: "1",
                    fill: "#F59E0B",
                    transform: "rotate(24 90 45)",
                }
                rect {
                    x: "8",
                    y: "48",
                    width: "5",
                    height: "3",
                    rx: "1",
                    fill: "#38BDF8",
                    transform: "rotate(-20 10 49)",
                }
            }
        },
        MascotState::SupportiveThinking => rsx! {
            svg {
                class: "mascot-overlay",
                view_box: "0 0 100 100",
                fill: "none",
                "aria-hidden": "true",
                // Gentle Glacier Blue thinking bubbles (calm, non-punitive tone)
                g { class: "mascot-wave",
                    circle {
                        cx: "82",
                        cy: "24",
                        r: "2.5",
                        fill: "#E0F2FE",
                        stroke: "#38BDF8",
                        stroke_width: "1.6",
                    }
                    circle {
                        cx: "88",
                        cy: "16",
                        r: "4",
                        fill: "#E0F2FE",
                        stroke: "#38BDF8",
                        stroke_width: "1.8",
                    }
                }
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_gsm_minimum_size_and_head_only_threshold() {
        assert_eq!(resolved_mascot_size(16), 32);
        assert_eq!(resolved_mascot_size(32), 32);
        assert_eq!(resolved_mascot_size(96), 96);

        assert!(uses_head_only(24));
        assert!(uses_head_only(32));
        assert!(uses_head_only(47));
        assert!(!uses_head_only(48));
        assert!(!uses_head_only(112));
    }

    #[test]
    fn enforces_at_least_15_percent_clear_space() {
        for size in [16, 32, 48, 80, 100, 112, 160] {
            let clamped = resolved_mascot_size(size);
            let space = clear_space_px(size);
            assert!(
                (space as f32) >= (clamped as f32) * 0.15,
                "clear space {space} must be >= 15% of {clamped}"
            );
        }
    }

    #[test]
    fn maps_all_five_mascot_states_to_classes_and_alt_text() {
        let states = [
            MascotState::IdleWelcome,
            MascotState::Listening { is_playing: true },
            MascotState::Listening { is_playing: false },
            MascotState::SpeakingPartner {
                is_ai_speaking: true,
            },
            MascotState::SpeakingPartner {
                is_ai_speaking: false,
            },
            MascotState::Celebration,
            MascotState::SupportiveThinking,
        ];

        for state in states {
            assert!(!state_class_name(state).is_empty());
            assert!(!state_alt_text(state).is_empty());
        }

        assert_ne!(
            state_class_name(MascotState::Listening { is_playing: true }),
            state_class_name(MascotState::Listening { is_playing: false })
        );
        assert_ne!(
            state_class_name(MascotState::SpeakingPartner {
                is_ai_speaking: true
            }),
            state_class_name(MascotState::SpeakingPartner {
                is_ai_speaking: false
            })
        );
    }
}

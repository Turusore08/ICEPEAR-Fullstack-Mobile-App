use dioxus::prelude::*;
use shared::MascotState;

use crate::components::widgets::resolve_media_url;
use crate::components::MascotView;

/// Supported IELTS Listening playback speed presets.
pub const PLAYBACK_SPEEDS: [f32; 4] = [0.75, 1.0, 1.25, 1.5];

/// Formats whole seconds as `MM:SS` using zero-padded digits for tabular alignment.
pub fn format_mm_ss(total_seconds: u32) -> String {
    let mins = total_seconds / 60;
    let secs = total_seconds % 60;
    format!("{mins:02}:{secs:02}")
}

/// Cycles cleanly through [`PLAYBACK_SPEEDS`] (`0.75 -> 1.0 -> 1.25 -> 1.5 -> 0.75`).
pub fn next_playback_speed(current: f32) -> f32 {
    let idx = PLAYBACK_SPEEDS
        .iter()
        .position(|&s| (s - current).abs() < 0.01)
        .unwrap_or(1);
    PLAYBACK_SPEEDS[(idx + 1) % PLAYBACK_SPEEDS.len()]
}

/// Clamps seek target seconds into `0..=duration`.
pub const fn clamp_audio_time(seconds: u32, duration: u32) -> u32 {
    if seconds > duration {
        duration
    } else {
        seconds
    }
}

/// Sticky Oxford Navy audio deck synced with `MascotState::Listening { is_playing }`.
#[component]
pub fn StickyAudioPlayer(
    part_label: String,
    track_title: String,
    #[props(optional)] audio_url: Option<String>,
    #[props(optional)] media_base_url: Option<String>,
    #[props(default = 360)] default_duration_secs: u32,
) -> Element {
    let mut is_playing = use_signal(|| false);
    let mut is_buffering = use_signal(|| false);
    let mut audio_error = use_signal(|| Option::<String>::None);
    let mut current_secs = use_signal(|| 0u32);
    let mut track_duration = use_signal(|| default_duration_secs.max(1));
    let mut playback_speed = use_signal(|| 1.0f32);
    let mut active_track = use_signal(|| (part_label.clone(), audio_url.clone()));

    // Reset playback position & pause cleanly whenever the user switches Listening Parts.
    if active_track() != (part_label.clone(), audio_url.clone()) {
        active_track.set((part_label.clone(), audio_url.clone()));
        is_playing.set(false);
        is_buffering.set(false);
        audio_error.set(None);
        current_secs.set(0);
        track_duration.set(default_duration_secs.max(1));
        let _ = document::eval(
            "const el = document.getElementById('icepear-listening-audio'); if (el) { el.pause(); el.currentTime = 0; el.load(); }",
        );
    }

    let resolved_src = audio_url
        .as_deref()
        .map(|url| resolve_media_url(url, media_base_url.as_deref()));
    let duration = track_duration().max(1);
    let playing = is_playing();
    let buffering = is_buffering();
    let err_msg = audio_error();
    let position = clamp_audio_time(current_secs(), duration);
    let speed = playback_speed();
    let audio_dom_id = "icepear-listening-audio";

    let sync_play = move |next_playing: bool| {
        if next_playing {
            spawn(async move {
                let mut eval = document::eval(&format!(
                    "const el = document.getElementById('{audio_dom_id}'); if (!el) {{ dioxus.send('Audio element unavailable'); }} else {{ el.playbackRate = {speed}; el.play().then(() => dioxus.send('')).catch((err) => dioxus.send((err && err.message) ? err.message : 'Unable to play audio')); }}"
                ));
                if let Ok(err) = eval.recv::<String>().await {
                    if !err.is_empty() {
                        is_playing.set(false);
                        is_buffering.set(false);
                        audio_error.set(Some(err));
                    }
                }
            });
        } else {
            let js = format!(
                "const el = document.getElementById('{audio_dom_id}'); if (el) {{ el.pause(); }}"
            );
            let _ = document::eval(&js);
        }
    };

    let sync_seek = move |target: u32| {
        let js = format!(
            "const el = document.getElementById('{audio_dom_id}'); if (el) {{ el.currentTime = {target}; }}"
        );
        let _ = document::eval(&js);
    };

    let sync_rate = move |rate: f32| {
        let js = format!(
            "const el = document.getElementById('{audio_dom_id}'); if (el) {{ el.playbackRate = {rate}; }}"
        );
        let _ = document::eval(&js);
    };

    rsx! {
        div { class: "audio-deck", role: "region", aria_label: "Listening audio player",
            if let Some(src) = resolved_src {
                audio {
                    key: "{part_label}-{src}",
                    id: "{audio_dom_id}",
                    src: "{src}",
                    preload: "metadata",
                    onloadedmetadata: move |_| {
                        spawn(async move {
                            let mut eval = document::eval(&format!(
                                "const el = document.getElementById('{audio_dom_id}'); dioxus.send(el && isFinite(el.duration) ? Math.round(el.duration) : 0);"
                            ));
                            if let Ok(secs) = eval.recv::<u32>().await {
                                if secs > 0 {
                                    track_duration.set(secs);
                                }
                            }
                        });
                    },
                    ontimeupdate: move |_| {
                        spawn(async move {
                            let mut eval = document::eval(&format!(
                                "const el = document.getElementById('{audio_dom_id}'); dioxus.send(el ? Math.floor(el.currentTime || 0) : 0);"
                            ));
                            if let Ok(secs) = eval.recv::<u32>().await {
                                current_secs.set(secs);
                            }
                        });
                    },
                    onwaiting: move |_| is_buffering.set(true),
                    oncanplay: move |_| {
                        is_buffering.set(false);
                        audio_error.set(None);
                    },
                    onplaying: move |_| {
                        is_buffering.set(false);
                        is_playing.set(true);
                        audio_error.set(None);
                    },
                    onpause: move |_| is_playing.set(false),
                    onended: move |_| {
                        is_playing.set(false);
                        is_buffering.set(false);
                    },
                    onerror: move |_| {
                        is_playing.set(false);
                        is_buffering.set(false);
                        audio_error.set(Some("Audio track unavailable".to_string()));
                    },
                }
            }

            div { class: "audio-deck__top",
                MascotView {
                    state: MascotState::Listening { is_playing: playing },
                    size: 52,
                    show_halo: true,
                }
                div { class: "audio-deck__meta",
                    span { class: "audio-deck__eyebrow", "{part_label}" }
                    p { class: "audio-deck__title", "{track_title}" }
                    span { class: "audio-deck__status",
                        if let Some(err) = err_msg {
                            "{err}"
                        } else if buffering {
                            "Buffering audio stream..."
                        } else if playing {
                            "Playing audio · Boreas is listening"
                        } else {
                            "Paused · Tap play to begin"
                        }
                    }
                }
                button {
                    r#type: "button",
                    class: "audio-speed-btn tabular-nums",
                    aria_label: "Change playback speed",
                    onclick: move |_| {
                        let next = next_playback_speed(playback_speed());
                        playback_speed.set(next);
                        sync_rate(next);
                    },
                    "{speed:.2}x"
                }
            }

            div { class: "audio-deck__seek-row",
                span { class: "audio-deck__time tabular-nums", "{format_mm_ss(position)}" }
                input {
                    r#type: "range",
                    class: "audio-seek-slider",
                    aria_label: "Seek audio track",
                    min: "0",
                    max: "{duration}",
                    value: "{position}",
                    oninput: move |evt| {
                        if let Ok(parsed) = evt.value().parse::<u32>() {
                            let clamped = clamp_audio_time(parsed, duration);
                            current_secs.set(clamped);
                            sync_seek(clamped);
                        }
                    },
                }
                span { class: "audio-deck__time tabular-nums", "{format_mm_ss(duration)}" }
            }

            div { class: "audio-deck__controls",
                button {
                    r#type: "button",
                    class: "audio-ctrl-btn",
                    aria_label: "Rewind 10 seconds",
                    onclick: move |_| {
                        let target = current_secs().saturating_sub(10);
                        current_secs.set(target);
                        sync_seek(target);
                    },
                    svg {
                        width: "18",
                        height: "18",
                        view_box: "0 0 24 24",
                        fill: "none",
                        stroke: "currentColor",
                        stroke_width: "2.2",
                        stroke_linecap: "round",
                        stroke_linejoin: "round",
                        "aria-hidden": "true",
                        path { d: "M3 12a9 9 0 1 0 3-6.7L3 8" }
                        path { d: "M3 3v5h5" }
                    }
                    span { class: "tabular-nums", "-10s" }
                }

                button {
                    r#type: "button",
                    class: "audio-play-btn",
                    aria_label: if playing { "Pause audio" } else { "Play audio" },
                    onclick: move |_| {
                        let next = !is_playing();
                        is_playing.set(next);
                        sync_play(next);
                    },
                    if playing {
                        svg {
                            width: "22",
                            height: "22",
                            view_box: "0 0 24 24",
                            fill: "currentColor",
                            "aria-hidden": "true",
                            rect { x: "6", y: "4", width: "4", height: "16", rx: "1" }
                            rect { x: "14", y: "4", width: "4", height: "16", rx: "1" }
                        }
                    } else {
                        svg {
                            width: "22",
                            height: "22",
                            view_box: "0 0 24 24",
                            fill: "currentColor",
                            "aria-hidden": "true",
                            polygon { points: "6,4 20,12 6,20" }
                        }
                    }
                }

                button {
                    r#type: "button",
                    class: "audio-ctrl-btn",
                    aria_label: "Forward 10 seconds",
                    onclick: move |_| {
                        let target = clamp_audio_time(current_secs().saturating_add(10), duration);
                        current_secs.set(target);
                        sync_seek(target);
                    },
                    span { class: "tabular-nums", "+10s" }
                    svg {
                        width: "18",
                        height: "18",
                        view_box: "0 0 24 24",
                        fill: "none",
                        stroke: "currentColor",
                        stroke_width: "2.2",
                        stroke_linecap: "round",
                        stroke_linejoin: "round",
                        "aria-hidden": "true",
                        path { d: "M21 12a9 9 0 1 1-3-6.7L21 8" }
                        path { d: "M21 3v5h-5" }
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
    fn formats_mm_ss_and_clamps_audio_time() {
        assert_eq!(format_mm_ss(0), "00:00");
        assert_eq!(format_mm_ss(65), "01:05");
        assert_eq!(format_mm_ss(360), "06:00");

        assert_eq!(clamp_audio_time(120, 360), 120);
        assert_eq!(clamp_audio_time(500, 360), 360);
    }

    #[test]
    fn cycles_playback_speeds_cleanly() {
        assert_eq!(next_playback_speed(0.75), 1.0);
        assert_eq!(next_playback_speed(1.0), 1.25);
        assert_eq!(next_playback_speed(1.25), 1.5);
        assert_eq!(next_playback_speed(1.5), 0.75);
    }
}

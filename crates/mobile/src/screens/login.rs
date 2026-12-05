use dioxus::prelude::*;
use shared::MascotState;

use crate::api::{default_api_base_url, save_session, ApiClient, StoredSession};
use crate::components::{
    ButtonVariant, Card, CardVariant, FeedbackBanner, FeedbackKind, MascotView, TactileButton,
};

/// Single-user personal owner login screen (no public registration).
#[component]
pub fn LoginScreen(
    initial_base_url: String,
    on_authenticated: EventHandler<StoredSession>,
    on_continue_offline: EventHandler<()>,
) -> Element {
    let mut base_url = use_signal(move || {
        if initial_base_url.trim().is_empty() {
            default_api_base_url().to_string()
        } else {
            initial_base_url
        }
    });
    let mut email = use_signal(String::new);
    let mut password = use_signal(String::new);
    let mut is_loading = use_signal(|| false);
    let mut error_msg = use_signal(|| Option::<String>::None);

    let submit_login = move |_| {
        let current_url = base_url();
        let current_email = email();
        let current_password = password();

        if current_email.trim().is_empty() || current_password.is_empty() {
            error_msg.set(Some("Enter your owner email and password to sign in.".to_string()));
            return;
        }

        is_loading.set(true);
        error_msg.set(None);

        spawn(async move {
            let client = ApiClient::new(current_url);
            match client.login(&current_email, &current_password).await {
                Ok(auth) => {
                    let session = StoredSession {
                        base_url: client.base_url().to_string(),
                        access_token: auth.access_token,
                        user: auth.user,
                    };
                    let _ = save_session(&session);
                    is_loading.set(false);
                    on_authenticated.call(session);
                }
                Err(err) => {
                    is_loading.set(false);
                    error_msg.set(Some(err.to_string()));
                }
            }
        });
    };

    let loading = is_loading();

    rsx! {
        section { class: "login-screen",
            Card { variant: CardVariant::Tinted,
                div { class: "login-hero",
                    MascotView {
                        state: if loading {
                            MascotState::SupportiveThinking
                        } else {
                            MascotState::IdleWelcome
                        },
                        size: 96,
                        show_halo: true,
                    }
                    h1 { class: "app-title", "ICEPEAR" }
                    p { class: "login-hero__sub",
                        "Personal IELTS Academic Space · Single-Owner Sign In"
                    }
                }
            }

            if let Some(err) = error_msg() {
                FeedbackBanner {
                    kind: FeedbackKind::Supportive,
                    title: "Connection or Sign-In Notice".to_string(),
                    message: err,
                }
            }

            Card {
                div { class: "login-form",
                    label { class: "form-field",
                        span { class: "form-field__label", "Backend Server URL" }
                        input {
                            r#type: "url",
                            class: "tactile-text-input",
                            value: "{base_url}",
                            placeholder: "http://127.0.0.1:8080",
                            disabled: loading,
                            oninput: move |evt| base_url.set(evt.value()),
                        }
                    }

                    label { class: "form-field",
                        span { class: "form-field__label", "Owner Email" }
                        input {
                            r#type: "email",
                            class: "tactile-text-input",
                            value: "{email}",
                            placeholder: "owner@icepear.local",
                            autocomplete: "username",
                            disabled: loading,
                            oninput: move |evt| email.set(evt.value()),
                        }
                    }

                    label { class: "form-field",
                        span { class: "form-field__label", "Password" }
                        input {
                            r#type: "password",
                            class: "tactile-text-input",
                            value: "{password}",
                            placeholder: "Enter owner password",
                            autocomplete: "current-password",
                            disabled: loading,
                            oninput: move |evt| password.set(evt.value()),
                        }
                    }

                    TactileButton {
                        variant: ButtonVariant::AmberCta,
                        full_width: true,
                        disabled: loading,
                        onclick: submit_login,
                        if loading { "Signing In..." } else { "Sign In to Personal Backend" }
                    }

                    TactileButton {
                        variant: ButtonVariant::Secondary,
                        full_width: true,
                        disabled: loading,
                        onclick: move |_| on_continue_offline.call(()),
                        "Continue Offline Preview"
                    }
                }
            }
        }
    }
}

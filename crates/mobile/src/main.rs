mod api;
mod components;
mod embedded_bank;
mod infra;
mod offline_media;
mod routes;
mod screens;

use dioxus::prelude::*;
use shared::{Domain, PublicSuite, SuiteSummary};
use uuid::Uuid;

use crate::api::{clear_session, default_api_base_url, load_session, ApiClient, StoredSession};
use crate::components::widgets::AnswerMap;
use crate::embedded_bank::{
    embedded_public_suite, embedded_suite_summaries, grade_embedded_suite,
};
use crate::routes::{AppRoute, BottomNavBar, NavTab};
use crate::screens::{
    listening_sections_from_suite, reading_passages_from_suite, writing_tasks_from_suite,
    HomeScreen, ListeningScreen, LoginScreen, MockResultSummary, ReadingScreen, ResultScreen,
    WritingScreen,
};

const STYLES: Asset = asset!("/assets/styles.css");

fn main() {
    dioxus::launch(App);
}

#[component]
fn App() -> Element {
    offline_media::use_offline_media_handler();

    let mut session = use_signal(load_session);
    let mut current_route = use_signal(|| AppRoute::Home);
    let mut selected_domain = use_signal(|| Domain::Listening);
    let mut live_catalog = use_signal(|| Option::<Vec<SuiteSummary>>::None);
    let mut loaded_suite = use_signal(|| Option::<PublicSuite>::None);
    let mut active_attempt_id = use_signal(|| Option::<Uuid>::None);
    let using_embedded_fallback = use_signal(|| false);
    let mut last_submitted_answers = use_signal(AnswerMap::new);
    let latest_result = use_signal(|| Option::<MockResultSummary>::None);
    let is_loading = use_signal(|| false);
    let mut network_error = use_signal(|| Option::<String>::None);

    // Fetch live Cambridge catalog automatically whenever a valid owner session is active.
    use_effect(move || {
        if let Some(sess) = session() {
            if live_catalog().is_none() {
                spawn(async move {
                    let client = ApiClient::new(sess.base_url);
                    match client.list_suites(&sess.access_token, None, None).await {
                        Ok(suites) => {
                            live_catalog.set(Some(suites));
                            network_error.set(None);
                        }
                        Err(err) => {
                            network_error.set(Some(format!(
                                "Using offline catalog ({err})"
                            )));
                        }
                    }
                });
            }
        }
    });

    let active_tab = current_route().active_tab();
    let show_bottom_nav = current_route() != AppRoute::Login;
    let media_base_url =
        infra::effective_media_base_url(session().as_ref(), using_embedded_fallback());
    let current_loaded_suite = loaded_suite();

    rsx! {
        document::Link { rel: "stylesheet", href: STYLES }
        div { class: "app-viewport",
            main {
                class: if show_bottom_nav {
                    "app-shell app-shell--with-nav"
                } else {
                    "app-shell"
                },
                match current_route() {
                    AppRoute::Login => rsx! {
                        LoginScreen {
                            initial_base_url: session()
                                .map(|s| s.base_url)
                                .unwrap_or_else(|| default_api_base_url().to_string()),
                            on_authenticated: move |new_session: StoredSession| {
                                session.set(Some(new_session));
                                live_catalog.set(None);
                                network_error.set(None);
                                current_route.set(AppRoute::Home);
                            },
                            on_continue_offline: move |_| {
                                current_route.set(AppRoute::Home);
                            },
                        }
                    },
                    AppRoute::Home => rsx! {
                        HomeScreen {
                            selected_domain,
                            catalog_override: Some(
                                live_catalog().unwrap_or_else(embedded_suite_summaries),
                            ),
                            session: session(),
                            is_loading: is_loading(),
                            network_error: network_error(),
                            on_open_login: move |_| current_route.set(AppRoute::Login),
                            on_logout: move |_| {
                                clear_session();
                                session.set(None);
                                live_catalog.set(None);
                                loaded_suite.set(None);
                                active_attempt_id.set(None);
                                network_error.set(None);
                            },
                            on_navigate: move |route| {
                                trigger_open_suite(
                                    route,
                                    session,
                                    current_route,
                                    loaded_suite,
                                    active_attempt_id,
                                    using_embedded_fallback,
                                    latest_result,
                                    is_loading,
                                    network_error,
                                );
                            },
                        }
                    },
                    AppRoute::Listening { test_key } => {
                        let submit_key = test_key.clone();
                        let sections_override = current_loaded_suite
                            .as_ref()
                            .filter(|s| s.test_key == test_key)
                            .map(listening_sections_from_suite);
                        rsx! {
                            ListeningScreen {
                                test_key,
                                sections_override,
                                media_base_url: media_base_url.clone(),
                                on_back: move |_| current_route.set(AppRoute::Home),
                                on_submit: move |submitted| {
                                    trigger_submit_objective(
                                        submit_key.clone(),
                                        Domain::Listening,
                                        submitted,
                                        session,
                                        active_attempt_id,
                                        last_submitted_answers,
                                        latest_result,
                                        is_loading,
                                        network_error,
                                        current_route,
                                    );
                                },
                            }
                        }
                    }
                    AppRoute::Reading { test_key } => {
                        let submit_key = test_key.clone();
                        let passages_override = current_loaded_suite
                            .as_ref()
                            .filter(|s| s.test_key == test_key)
                            .map(reading_passages_from_suite);
                        rsx! {
                            ReadingScreen {
                                test_key,
                                passages_override,
                                media_base_url: media_base_url.clone(),
                                on_back: move |_| current_route.set(AppRoute::Home),
                                on_submit: move |submitted| {
                                    trigger_submit_objective(
                                        submit_key.clone(),
                                        Domain::Reading,
                                        submitted,
                                        session,
                                        active_attempt_id,
                                        last_submitted_answers,
                                        latest_result,
                                        is_loading,
                                        network_error,
                                        current_route,
                                    );
                                },
                            }
                        }
                    }
                    AppRoute::Writing { test_key } => {
                        let tasks_override = current_loaded_suite
                            .as_ref()
                            .filter(|s| s.test_key == test_key)
                            .map(writing_tasks_from_suite);
                        rsx! {
                            WritingScreen {
                                test_key,
                                tasks_override,
                                session: session(),
                                media_base_url: media_base_url.clone(),
                                on_back: move |_| current_route.set(AppRoute::Home),
                                on_finish: move |_| current_route.set(AppRoute::Home),
                            }
                        }
                    }
                    AppRoute::Result { test_key, domain } => {
                        let retry_key = test_key.clone();
                        rsx! {
                            ResultScreen {
                                test_key,
                                domain,
                                submitted_answers: Some(last_submitted_answers()),
                                result_override: latest_result(),
                                on_retry: move |_| {
                                    last_submitted_answers.set(AnswerMap::new());
                                    trigger_open_suite(
                                        AppRoute::for_suite(domain, retry_key.clone()),
                                        session,
                                        current_route,
                                        loaded_suite,
                                        active_attempt_id,
                                        using_embedded_fallback,
                                        latest_result,
                                        is_loading,
                                        network_error,
                                    );
                                },
                                on_back_home: move |_| current_route.set(AppRoute::Home),
                            }
                        }
                    }
                }
            }

            if show_bottom_nav {
                BottomNavBar {
                    active: active_tab,
                    on_select: move |tab| match tab {
                        NavTab::Home => current_route.set(AppRoute::Home),
                        NavTab::Listening => {
                            selected_domain.set(Domain::Listening);
                            current_route.set(AppRoute::Home);
                        }
                        NavTab::Reading => {
                            selected_domain.set(Domain::Reading);
                            current_route.set(AppRoute::Home);
                        }
                        NavTab::Writing => {
                            selected_domain.set(Domain::Writing);
                            current_route.set(AppRoute::Home);
                        }
                    },
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn trigger_open_suite(
    route: AppRoute,
    session: Signal<Option<StoredSession>>,
    mut current_route: Signal<AppRoute>,
    mut loaded_suite: Signal<Option<PublicSuite>>,
    mut active_attempt_id: Signal<Option<Uuid>>,
    mut using_embedded_fallback: Signal<bool>,
    mut latest_result: Signal<Option<MockResultSummary>>,
    mut is_loading: Signal<bool>,
    mut network_error: Signal<Option<String>>,
) {
    loaded_suite.set(None);
    active_attempt_id.set(None);
    using_embedded_fallback.set(false);
    latest_result.set(None);
    network_error.set(None);

    let (test_key, is_objective) = match &route {
        AppRoute::Listening { test_key } | AppRoute::Reading { test_key } => {
            (test_key.clone(), true)
        }
        AppRoute::Writing { test_key } => (test_key.clone(), false),
        _ => {
            current_route.set(route);
            return;
        }
    };

    let Some(sess) = session() else {
        using_embedded_fallback.set(true);
        loaded_suite.set(embedded_public_suite(&test_key));
        current_route.set(route);
        return;
    };

    is_loading.set(true);
    spawn(async move {
        let client = ApiClient::new(sess.base_url);
        match client.get_public_suite(&sess.access_token, &test_key).await {
            Ok(public_suite) => {
                using_embedded_fallback.set(false);
                loaded_suite.set(Some(public_suite));
                if is_objective {
                    if let Ok(attempt) = client.create_attempt(&sess.access_token, &test_key).await
                    {
                        active_attempt_id.set(Some(attempt.attempt_id));
                    }
                }
                is_loading.set(false);
                current_route.set(route);
            }
            Err(err) => {
                using_embedded_fallback.set(true);
                loaded_suite.set(embedded_public_suite(&test_key));
                is_loading.set(false);
                network_error.set(Some(format!(
                    "Backend unreachable ({err}); opened standalone suite."
                )));
                current_route.set(route);
            }
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn trigger_submit_objective(
    test_key: String,
    domain: Domain,
    submitted: AnswerMap,
    session: Signal<Option<StoredSession>>,
    active_attempt_id: Signal<Option<Uuid>>,
    mut last_submitted_answers: Signal<AnswerMap>,
    mut latest_result: Signal<Option<MockResultSummary>>,
    mut is_loading: Signal<bool>,
    mut network_error: Signal<Option<String>>,
    mut current_route: Signal<AppRoute>,
) {
    last_submitted_answers.set(submitted.clone());
    latest_result.set(None);

    if let (Some(sess), Some(attempt_id)) = (session(), active_attempt_id()) {
        is_loading.set(true);
        spawn(async move {
            let client = ApiClient::new(sess.base_url);
            match client
                .submit_attempt(&sess.access_token, attempt_id, &submitted)
                .await
            {
                Ok(res) => {
                    latest_result.set(Some(MockResultSummary::from(&res)));
                    is_loading.set(false);
                    current_route.set(AppRoute::Result { test_key, domain });
                }
                Err(err) => {
                    latest_result.set(grade_embedded_suite(&test_key, &submitted));
                    is_loading.set(false);
                    network_error.set(Some(format!(
                        "Backend grading unavailable ({err}); graded locally."
                    )));
                    current_route.set(AppRoute::Result { test_key, domain });
                }
            }
        });
    } else {
        latest_result.set(grade_embedded_suite(&test_key, &submitted));
        current_route.set(AppRoute::Result { test_key, domain });
    }
}

#[cfg(test)]
mod android_packaging_tests {
    use std::fs;
    use std::path::PathBuf;

    fn mobile_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
    }

    #[test]
    fn dioxus_toml_configures_android_bundle_and_gsm_icon() {
        let toml_text =
            fs::read_to_string(mobile_root().join("Dioxus.toml")).expect("Dioxus.toml must exist");
        assert!(toml_text.contains("identifier = \"com.icepear.ielts\""));
        assert!(toml_text.contains("assets/mascot/head_badge.png"));
        assert!(toml_text.contains("min_sdk = 26"));
        assert!(toml_text.contains("target_sdk = 35"));
    }

    #[test]
    fn android_manifest_and_network_security_config_declare_required_permissions() {
        let manifest = fs::read_to_string(mobile_root().join("android/AndroidManifest.xml"))
            .expect("AndroidManifest.xml must exist");
        for required in [
            "android.permission.INTERNET",
            "android.permission.ACCESS_NETWORK_STATE",
            "android.permission.MODIFY_AUDIO_SETTINGS",
            "android.permission.WAKE_LOCK",
            "adjustResize",
            "@xml/network_security_config",
        ] {
            assert!(
                manifest.contains(required),
                "AndroidManifest.xml missing required entry: {required}"
            );
        }

        let net_sec = fs::read_to_string(
            mobile_root().join("android/res/xml/network_security_config.xml"),
        )
        .expect("network_security_config.xml must exist");
        assert!(net_sec.contains("10.0.2.2"));
        assert!(net_sec.contains("cleartextTrafficPermitted=\"false\""));
    }
}

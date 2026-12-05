mod components;
mod routes;
mod screens;

use dioxus::prelude::*;
use shared::Domain;

use crate::components::widgets::AnswerMap;
use crate::routes::{AppRoute, BottomNavBar, NavTab};
use crate::screens::{HomeScreen, ListeningScreen, ReadingScreen, ResultScreen, WritingScreen};

const STYLES: Asset = asset!("/assets/styles.css");

fn main() {
    dioxus::launch(App);
}

#[component]
fn App() -> Element {
    let mut current_route = use_signal(|| AppRoute::Home);
    let mut selected_domain = use_signal(|| Domain::Listening);
    let mut last_submitted_answers = use_signal(AnswerMap::new);

    let active_tab = current_route().active_tab();

    rsx! {
        document::Link { rel: "stylesheet", href: STYLES }
        div { class: "app-viewport",
            main { class: "app-shell app-shell--with-nav",
                match current_route() {
                    AppRoute::Home => rsx! {
                        HomeScreen {
                            selected_domain,
                            on_navigate: move |route| current_route.set(route),
                        }
                    },
                    AppRoute::Listening { test_key } => {
                        let result_key = test_key.clone();
                        rsx! {
                            ListeningScreen {
                                test_key,
                                on_back: move |_| current_route.set(AppRoute::Home),
                                on_submit: move |submitted| {
                                    last_submitted_answers.set(submitted);
                                    current_route.set(AppRoute::Result {
                                        test_key: result_key.clone(),
                                        domain: Domain::Listening,
                                    });
                                },
                            }
                        }
                    }
                    AppRoute::Reading { test_key } => {
                        let result_key = test_key.clone();
                        rsx! {
                            ReadingScreen {
                                test_key,
                                on_back: move |_| current_route.set(AppRoute::Home),
                                on_submit: move |submitted| {
                                    last_submitted_answers.set(submitted);
                                    current_route.set(AppRoute::Result {
                                        test_key: result_key.clone(),
                                        domain: Domain::Reading,
                                    });
                                },
                            }
                        }
                    }
                    AppRoute::Writing { test_key } => rsx! {
                        WritingScreen {
                            test_key,
                            on_back: move |_| current_route.set(AppRoute::Home),
                            on_finish: move |_| current_route.set(AppRoute::Home),
                        }
                    },
                    AppRoute::Result { test_key, domain } => {
                        let retry_key = test_key.clone();
                        rsx! {
                            ResultScreen {
                                test_key,
                                domain,
                                submitted_answers: Some(last_submitted_answers()),
                                on_retry: move |_| {
                                    last_submitted_answers.set(AnswerMap::new());
                                    current_route.set(AppRoute::for_suite(domain, retry_key.clone()));
                                },
                                on_back_home: move |_| current_route.set(AppRoute::Home),
                            }
                        }
                    }
                }
            }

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

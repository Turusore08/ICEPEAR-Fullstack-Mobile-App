mod components;
mod routes;
mod screens;

use dioxus::prelude::*;
use shared::{Domain, MascotState};

use crate::routes::{AppRoute, BottomNavBar, NavTab, RoutePlaceholderScreen};
use crate::screens::HomeScreen;

const STYLES: Asset = asset!("/assets/styles.css");

fn main() {
    dioxus::launch(App);
}

#[component]
fn App() -> Element {
    let mut current_route = use_signal(|| AppRoute::Home);
    let mut selected_domain = use_signal(|| Domain::Listening);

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
                            RoutePlaceholderScreen {
                                title: "Listening Practice".to_string(),
                                test_key,
                                subtitle: "Audio player & 40-question Listening workspace (lands in F10)."
                                    .to_string(),
                                mascot_state: MascotState::Listening { is_playing: true },
                                on_back: move |_| current_route.set(AppRoute::Home),
                                on_view_result: move |_| {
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
                            RoutePlaceholderScreen {
                                title: "Reading Practice".to_string(),
                                test_key,
                                subtitle: "Passage reader & 11-widget IELTS workspace (lands in F11)."
                                    .to_string(),
                                mascot_state: MascotState::SupportiveThinking,
                                on_back: move |_| current_route.set(AppRoute::Home),
                                on_view_result: move |_| {
                                    current_route.set(AppRoute::Result {
                                        test_key: result_key.clone(),
                                        domain: Domain::Reading,
                                    });
                                },
                            }
                        }
                    }
                    AppRoute::Writing { test_key } => {
                        let result_key = test_key.clone();
                        rsx! {
                            RoutePlaceholderScreen {
                                title: "Writing Practice".to_string(),
                                test_key,
                                subtitle: "Task 1/2 essay editor & NLP AI Band Scorer (lands in F12)."
                                    .to_string(),
                                mascot_state: MascotState::SupportiveThinking,
                                on_back: move |_| current_route.set(AppRoute::Home),
                                on_view_result: move |_| {
                                    current_route.set(AppRoute::Result {
                                        test_key: result_key.clone(),
                                        domain: Domain::Writing,
                                    });
                                },
                            }
                        }
                    }
                    AppRoute::Result { test_key, domain } => rsx! {
                        RoutePlaceholderScreen {
                            title: format!("{domain:?} Mock Result"),
                            test_key,
                            subtitle: "Celebration badge & per-question answer review (lands in F13)."
                                .to_string(),
                            mascot_state: MascotState::Celebration,
                            on_back: move |_| current_route.set(AppRoute::Home),
                        }
                    },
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

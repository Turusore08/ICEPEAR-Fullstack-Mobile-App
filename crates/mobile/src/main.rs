use dioxus::prelude::*;
use shared::theme::colors;
use shared::MascotState;

const STYLES: Asset = asset!("/assets/styles.css");

fn main() {
    dioxus::launch(App);
}

#[component]
fn App() -> Element {
    let mascot_state = use_signal(|| MascotState::IdleWelcome);

    rsx! {
        document::Link { rel: "stylesheet", href: STYLES }
        main {
            class: "app-shell",
            style: "background-color: {colors::FROST_WHITE}; color: {colors::OXFORD_NAVY};",
            header { class: "app-header",
                h1 { "ICEPEAR" }
                span { class: "badge", "IELTS Academic" }
            }
            section { class: "mascot-card",
                div { class: "mascot-stage",
                    p { "Boreas / Pip — {mascot_state():?}" }
                }
            }
            section { class: "domain-grid",
                button { class: "domain-btn", "Listening (16 Suites)" }
                button { class: "domain-btn", "Reading (16 Suites)" }
                button { class: "domain-btn", "Writing (16 Suites)" }
            }
        }
    }
}

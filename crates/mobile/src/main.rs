mod components;

use dioxus::prelude::*;
use shared::MascotState;

use crate::components::{
    BandBadge, BandBadgeVariant, ButtonVariant, Card, CardVariant, FeedbackBanner, FeedbackKind,
    MascotView, ProgressBar, ProgressVariant, TactileButton,
};

const STYLES: Asset = asset!("/assets/styles.css");

fn main() {
    dioxus::launch(App);
}

#[component]
fn App() -> Element {
    let mascot_state = use_signal(|| MascotState::IdleWelcome);

    rsx! {
        document::Link { rel: "stylesheet", href: STYLES }
        main { class: "app-shell",
            header { class: "app-header",
                h1 { class: "app-title", "ICEPEAR" }
                BandBadge { band: 8.0, variant: BandBadgeVariant::Target }
            }
            Card { variant: CardVariant::Tinted,
                MascotView {
                    state: mascot_state(),
                    size: 112,
                    caption: Some("Ready for today's IELTS Academic session!".to_string()),
                }
                ProgressBar {
                    value: 65.0,
                    variant: ProgressVariant::Glacier,
                    label: "Cambridge 18 Progress".to_string(),
                    value_text: "26 / 40".to_string(),
                }
            }
            FeedbackBanner {
                kind: FeedbackKind::Correct,
                title: "Design tokens ready".to_string(),
                message: "WCAG AA palette and tactile UI primitives initialized.".to_string(),
            }
            TactileButton { variant: ButtonVariant::AmberCta, full_width: true,
                "Start Practice"
            }
        }
    }
}

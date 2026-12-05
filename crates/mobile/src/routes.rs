use dioxus::prelude::*;
use shared::{Domain, MascotState};

use crate::components::{
    BandBadge, BandBadgeVariant, ButtonVariant, Card, CardVariant, FeedbackBanner, FeedbackKind,
    MascotView, TactileButton,
};

/// Top-level navigation routes across ICEPEAR mobile screens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppRoute {
    Login,
    Home,
    Listening { test_key: String },
    Reading { test_key: String },
    Writing { test_key: String },
    Result { test_key: String, domain: Domain },
}

/// Active tab indicator for the persistent mobile bottom navigation bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavTab {
    Home,
    Listening,
    Reading,
    Writing,
}

impl AppRoute {
    /// Builds the practice route corresponding to a suite's domain and `test_key`.
    pub fn for_suite(domain: Domain, test_key: impl Into<String>) -> Self {
        let test_key = test_key.into();
        match domain {
            Domain::Listening => Self::Listening { test_key },
            Domain::Reading => Self::Reading { test_key },
            Domain::Writing => Self::Writing { test_key },
        }
    }

    /// Maps the current route to its highlighted bottom navigation tab.
    pub fn active_tab(&self) -> NavTab {
        match self {
            Self::Login | Self::Home => NavTab::Home,
            Self::Listening { .. } => NavTab::Listening,
            Self::Reading { .. } => NavTab::Reading,
            Self::Writing { .. } => NavTab::Writing,
            Self::Result { domain, .. } => match domain {
                Domain::Listening => NavTab::Listening,
                Domain::Reading => NavTab::Reading,
                Domain::Writing => NavTab::Writing,
            },
        }
    }
}

/// Fixed bottom navigation bar with safe-area padding and >= 44px touch targets.
#[component]
pub fn BottomNavBar(
    active: NavTab,
    on_select: EventHandler<NavTab>,
) -> Element {
    rsx! {
        nav {
            class: "bottom-nav",
            aria_label: "Primary navigation",
            BottomNavItem {
                label: "Home".to_string(),
                is_active: active == NavTab::Home,
                onclick: move |_| on_select.call(NavTab::Home),
                svg {
                    width: "22",
                    height: "22",
                    view_box: "0 0 24 24",
                    fill: "none",
                    stroke: "currentColor",
                    stroke_width: "2",
                    stroke_linecap: "round",
                    stroke_linejoin: "round",
                    "aria-hidden": "true",
                    path { d: "M3 10.5L12 3l9 7.5" }
                    path { d: "M5 9.5V20a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1V9.5" }
                }
            }
            BottomNavItem {
                label: "Listening".to_string(),
                is_active: active == NavTab::Listening,
                onclick: move |_| on_select.call(NavTab::Listening),
                svg {
                    width: "22",
                    height: "22",
                    view_box: "0 0 24 24",
                    fill: "none",
                    stroke: "currentColor",
                    stroke_width: "2",
                    stroke_linecap: "round",
                    stroke_linejoin: "round",
                    "aria-hidden": "true",
                    path { d: "M3 18v-6a9 9 0 0 1 18 0v6" }
                    path { d: "M21 19a2 2 0 0 1-2 2h-1a2 2 0 0 1-2-2v-3a2 2 0 0 1 2-2h3z" }
                    path { d: "M3 19a2 2 0 0 0 2 2h1a2 2 0 0 0 2-2v-3a2 2 0 0 0-2-2H3z" }
                }
            }
            BottomNavItem {
                label: "Reading".to_string(),
                is_active: active == NavTab::Reading,
                onclick: move |_| on_select.call(NavTab::Reading),
                svg {
                    width: "22",
                    height: "22",
                    view_box: "0 0 24 24",
                    fill: "none",
                    stroke: "currentColor",
                    stroke_width: "2",
                    stroke_linecap: "round",
                    stroke_linejoin: "round",
                    "aria-hidden": "true",
                    path { d: "M2 4h6a4 4 0 0 1 4 4v13a3 3 0 0 0-3-3H2z" }
                    path { d: "M22 4h-6a4 4 0 0 0-4 4v13a3 3 0 0 1 3-3h7z" }
                }
            }
            BottomNavItem {
                label: "Writing".to_string(),
                is_active: active == NavTab::Writing,
                onclick: move |_| on_select.call(NavTab::Writing),
                svg {
                    width: "22",
                    height: "22",
                    view_box: "0 0 24 24",
                    fill: "none",
                    stroke: "currentColor",
                    stroke_width: "2",
                    stroke_linecap: "round",
                    stroke_linejoin: "round",
                    "aria-hidden": "true",
                    path { d: "M12 20h9" }
                    path { d: "M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4Z" }
                }
            }
        }
    }
}

#[component]
fn BottomNavItem(
    label: String,
    is_active: bool,
    onclick: EventHandler<MouseEvent>,
    children: Element,
) -> Element {
    let class = if is_active {
        "bottom-nav__item bottom-nav__item--active"
    } else {
        "bottom-nav__item"
    };

    rsx! {
        button {
            r#type: "button",
            class: "{class}",
            aria_current: if is_active { "page" } else { "false" },
            onclick: move |evt| onclick.call(evt),
            {children}
            span { class: "bottom-nav__label", "{label}" }
        }
    }
}

/// Temporary shell view for routes whose full screens land in F10–F13.
#[allow(dead_code)]
#[component]
pub fn RoutePlaceholderScreen(
    title: String,
    test_key: String,
    subtitle: String,
    mascot_state: MascotState,
    on_back: EventHandler<()>,
    #[props(optional)] on_view_result: Option<EventHandler<()>>,
) -> Element {
    rsx! {
        section { class: "route-shell",
            header { class: "route-topbar",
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
                BandBadge { band: 8.0, variant: BandBadgeVariant::Target }
            }
            Card { variant: CardVariant::Tinted,
                div { class: "route-placeholder__body",
                    MascotView { state: mascot_state, size: 96 }
                    h2 { class: "route-placeholder__title", "{title}" }
                    p { class: "route-placeholder__key", "{test_key}" }
                }
            }
            FeedbackBanner {
                kind: FeedbackKind::Supportive,
                title: "Practice Workspace".to_string(),
                message: subtitle,
            }
            if let Some(handler) = on_view_result {
                TactileButton {
                    variant: ButtonVariant::AmberCta,
                    full_width: true,
                    onclick: move |_| handler.call(()),
                    "Preview Result Screen"
                }
            }
            TactileButton {
                variant: ButtonVariant::Secondary,
                full_width: true,
                onclick: move |_| on_back.call(()),
                "Back to Catalog"
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_domain_routes_and_resolves_active_tabs() {
        let l = AppRoute::for_suite(Domain::Listening, "C19_T1_L");
        let r = AppRoute::for_suite(Domain::Reading, "C18_T3_R");
        let w = AppRoute::for_suite(Domain::Writing, "C18_T1_W");
        let res = AppRoute::Result {
            test_key: "C19_T1_L".to_string(),
            domain: Domain::Listening,
        };

        assert_eq!(AppRoute::Home.active_tab(), NavTab::Home);
        assert_eq!(l.active_tab(), NavTab::Listening);
        assert_eq!(r.active_tab(), NavTab::Reading);
        assert_eq!(w.active_tab(), NavTab::Writing);
        assert_eq!(res.active_tab(), NavTab::Listening);
    }
}

use dioxus::prelude::*;
use shared::{domain_sort_rank, BookSortOrder, Domain, MascotState, SuiteSummary};

use crate::api::StoredSession;
use crate::components::{
    BandBadge, BandBadgeVariant, Card, CardVariant, FeedbackBanner, FeedbackKind, MascotView,
    ProgressBar, ProgressVariant,
};
use crate::routes::AppRoute;

/// Sorts [`SuiteSummary`] items by `(book_number [ASC|DESC], test_number ASC, domain, test_key)`.
///
/// Guarantees `C18_T1_*` always precedes `C18_T2_*` regardless of book sort direction.
pub fn sort_suite_summaries(suites: &mut [SuiteSummary], book_order: BookSortOrder) {
    suites.sort_by(|a, b| {
        let book_cmp = match book_order {
            BookSortOrder::Ascending => a.book_number.cmp(&b.book_number),
            BookSortOrder::Descending => b.book_number.cmp(&a.book_number),
        };
        book_cmp
            .then_with(|| a.test_number.cmp(&b.test_number))
            .then_with(|| domain_sort_rank(a.domain).cmp(&domain_sort_rank(b.domain)))
            .then_with(|| a.test_key.cmp(&b.test_key))
    });
}

/// Builds the full 48-suite Cambridge 16–19 catalog sorted deterministically.
///
/// Reflects the documented dataset edge case where `C18_T1_W` has 1 section (`Task 1` only)
/// rather than hardcoding 2 tasks for every Writing suite.
pub fn default_cambridge_catalog(book_order: BookSortOrder) -> Vec<SuiteSummary> {
    let mut suites = Vec::with_capacity(48);

    for book_number in 16..=19u16 {
        let book = format!("Cambridge {book_number} Academy");
        for test_number in 1..=4u16 {
            for domain in [Domain::Listening, Domain::Reading, Domain::Writing] {
                let suffix = match domain {
                    Domain::Listening => "L",
                    Domain::Reading => "R",
                    Domain::Writing => "W",
                };
                let test_key = format!("C{book_number}_T{test_number}_{suffix}");
                let (total_questions, section_count) = match domain {
                    Domain::Listening => (40, 4),
                    Domain::Reading => (40, 3),
                    Domain::Writing if test_key == "C18_T1_W" => (1, 1),
                    Domain::Writing => (2, 2),
                };

                suites.push(SuiteSummary {
                    test_key,
                    book: book.clone(),
                    book_number,
                    test_number,
                    domain,
                    total_questions,
                    section_count,
                });
            }
        }
    }

    sort_suite_summaries(&mut suites, book_order);
    suites
}

/// Filters a sorted catalog by domain and optional Cambridge book number.
pub fn filter_catalog(
    suites: &[SuiteSummary],
    domain: Domain,
    book_filter: Option<u16>,
) -> Vec<SuiteSummary> {
    suites
        .iter()
        .filter(|suite| {
            suite.domain == domain
                && book_filter
                    .map(|book| suite.book_number == book)
                    .unwrap_or(true)
        })
        .cloned()
        .collect()
}

fn domain_label(domain: Domain) -> &'static str {
    match domain {
        Domain::Listening => "Listening",
        Domain::Reading => "Reading",
        Domain::Writing => "Writing",
    }
}

fn suite_meta_copy(suite: &SuiteSummary) -> String {
    match suite.domain {
        Domain::Listening => format!(
            "{} Parts · {} Questions",
            suite.section_count, suite.total_questions
        ),
        Domain::Reading => format!(
            "{} Passages · {} Questions",
            suite.section_count, suite.total_questions
        ),
        Domain::Writing if suite.section_count == 1 => {
            "1 Task · Task 1 Only".to_string()
        }
        Domain::Writing => format!("{} Tasks · AI Band Scorer", suite.section_count),
    }
}

/// Home / Learning Dashboard screen with Boreas `IdleWelcome`, Target Band card,
/// domain filter, and sorted Cambridge 16–19 Test 1–4 catalog.
#[component]
pub fn HomeScreen(
    selected_domain: Signal<Domain>,
    #[props(optional)] catalog_override: Option<Vec<SuiteSummary>>,
    #[props(optional)] session: Option<StoredSession>,
    #[props(default = false)] is_loading: bool,
    #[props(optional)] network_error: Option<String>,
    on_open_login: EventHandler<()>,
    on_logout: EventHandler<()>,
    on_navigate: EventHandler<AppRoute>,
) -> Element {
    let mut selected_book = use_signal(|| Option::<u16>::None);
    let mut book_order = use_signal(|| BookSortOrder::Descending);

    let mut catalog =
        catalog_override.unwrap_or_else(|| default_cambridge_catalog(book_order()));
    sort_suite_summaries(&mut catalog, book_order());
    let visible_suites = filter_catalog(&catalog, selected_domain(), selected_book());

    let (owner_greeting, target_band, current_band, progress_meta) = match &session {
        Some(sess) => {
            let avg = sess
                .user
                .progress
                .average_listening_band
                .or(sess.user.progress.average_reading_band)
                .unwrap_or(7.5);
            (
                format!("Welcome back, {}", sess.user.name),
                sess.user.target_band,
                avg,
                format!(
                    "{} completed · {} suites synced",
                    sess.user.progress.completed_attempts,
                    catalog.len()
                ),
            )
        }
        None => (
            "Ready for today's practice?".to_string(),
            8.0_f32,
            7.5_f32,
            "Offline Preview · 48 Suites".to_string(),
        ),
    };
    let domain_count = visible_suites.len();
    let is_signed_in = session.is_some();

    rsx! {
        div { class: "home-screen",
            header { class: "app-header",
                div { class: "brand-lockup",
                    MascotView {
                        state: MascotState::IdleWelcome,
                        size: 36,
                        show_halo: true,
                    }
                    div { class: "brand-lockup__text",
                        h1 { class: "app-title", "ICEPEAR" }
                        span { class: "brand-subtitle",
                            if is_signed_in {
                                "Synced to Backend"
                            } else {
                                "IELTS Academic Personal"
                            }
                        }
                    }
                }
                div { class: "header-actions",
                    if is_signed_in {
                        button {
                            r#type: "button",
                            class: "auth-pill-btn",
                            onclick: move |_| on_logout.call(()),
                            "Sign Out"
                        }
                    } else {
                        button {
                            r#type: "button",
                            class: "auth-pill-btn auth-pill-btn--accent",
                            onclick: move |_| on_open_login.call(()),
                            "Sign In"
                        }
                    }
                    BandBadge { band: target_band, variant: BandBadgeVariant::Target }
                }
            }

            if is_loading {
                FeedbackBanner {
                    kind: FeedbackKind::Supportive,
                    title: "Syncing with ICEPEAR Backend...".to_string(),
                    message: "Loading live suite content and saving your session.".to_string(),
                }
            } else if let Some(err) = network_error {
                FeedbackBanner {
                    kind: FeedbackKind::Supportive,
                    title: "Offline Fallback Active".to_string(),
                    message: err,
                }
            }

            Card { variant: CardVariant::Tinted,
                div { class: "welcome-hero",
                    MascotView {
                        state: MascotState::IdleWelcome,
                        size: 88,
                        show_halo: true,
                    }
                    div { class: "welcome-hero__copy",
                        p { class: "welcome-hero__eyebrow", "Boreas says hi" }
                        h2 { class: "welcome-hero__heading", "{owner_greeting}" }
                        p { class: "welcome-hero__sub",
                            "Cambridge 16–19 tests are organized and ready."
                        }
                    }
                }
                div { class: "target-panel",
                    div { class: "target-panel__row",
                        span { class: "target-panel__label", "Personal Band Progress" }
                        BandBadge { band: current_band }
                    }
                    ProgressBar {
                        value: (current_band / target_band.max(1.0)) * 100.0,
                        variant: ProgressVariant::AmberHighBand,
                        label: format!("Target Band {target_band:.1}"),
                        value_text: progress_meta,
                    }
                }
            }

            section { class: "catalog-controls", aria_label: "Practice domain filter",
                div { class: "domain-switcher", role: "tablist",
                    for domain in [Domain::Listening, Domain::Reading, Domain::Writing] {
                        {
                            let is_active = selected_domain() == domain;
                            let btn_class = if is_active {
                                "domain-tab domain-tab--active"
                            } else {
                                "domain-tab"
                            };
                            rsx! {
                                button {
                                    key: "{domain_label(domain)}",
                                    r#type: "button",
                                    role: "tab",
                                    aria_selected: if is_active { "true" } else { "false" },
                                    class: "{btn_class}",
                                    onclick: move |_| selected_domain.set(domain),
                                    "{domain_label(domain)}"
                                }
                            }
                        }
                    }
                }

                div { class: "book-filter-row",
                    div { class: "book-chips",
                        button {
                            r#type: "button",
                            class: if selected_book().is_none() {
                                "book-chip book-chip--active"
                            } else {
                                "book-chip"
                            },
                            onclick: move |_| selected_book.set(None),
                            "All"
                        }
                        for book_num in [19u16, 18, 17, 16] {
                            {
                                let active = selected_book() == Some(book_num);
                                rsx! {
                                    button {
                                        key: "{book_num}",
                                        r#type: "button",
                                        class: if active {
                                            "book-chip book-chip--active"
                                        } else {
                                            "book-chip"
                                        },
                                        onclick: move |_| selected_book.set(Some(book_num)),
                                        "C{book_num}"
                                    }
                                }
                            }
                        }
                    }
                    button {
                        r#type: "button",
                        class: "sort-toggle-btn",
                        onclick: move |_| {
                            let next = match book_order() {
                                BookSortOrder::Descending => BookSortOrder::Ascending,
                                BookSortOrder::Ascending => BookSortOrder::Descending,
                            };
                            book_order.set(next);
                        },
                        {match book_order() {
                            BookSortOrder::Descending => "C19 → C16",
                            BookSortOrder::Ascending => "C16 → C19",
                        }}
                    }
                }
            }

            section { class: "catalog-section",
                div { class: "catalog-section__header",
                    h2 { class: "catalog-section__title",
                        "{domain_label(selected_domain())} Catalog"
                    }
                    span { class: "catalog-section__count tabular-nums",
                        "{domain_count} suites"
                    }
                }

                div { class: "suite-list",
                    for suite in visible_suites {
                        {
                            let route = AppRoute::for_suite(suite.domain, suite.test_key.clone());
                            let meta = suite_meta_copy(&suite);
                            let is_single_task =
                                suite.domain == Domain::Writing && suite.section_count == 1;
                            rsx! {
                                Card {
                                    key: "{suite.test_key}",
                                    interactive: true,
                                    onclick: move |_| on_navigate.call(route.clone()),
                                    div { class: "suite-row",
                                        div { class: "suite-row__badge tabular-nums",
                                            "T{suite.test_number}"
                                        }
                                        div { class: "suite-row__info",
                                            p { class: "suite-row__title",
                                                "Cambridge {suite.book_number} · Test {suite.test_number}"
                                            }
                                            p { class: "suite-row__meta", "{meta}" }
                                        }
                                        div { class: "suite-row__trailing",
                                            if is_single_task {
                                                span { class: "suite-note-pill", "Task 1" }
                                            }
                                            svg {
                                                width: "18",
                                                height: "18",
                                                view_box: "0 0 24 24",
                                                fill: "none",
                                                stroke: "currentColor",
                                                stroke_width: "2.4",
                                                stroke_linecap: "round",
                                                stroke_linejoin: "round",
                                                "aria-hidden": "true",
                                                path { d: "M9 18l6-6-6-6" }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cmp::Ordering;

    use super::*;

    #[test]
    fn builds_48_suites_and_keeps_c18_t1_before_c18_t2() {
        let desc = default_cambridge_catalog(BookSortOrder::Descending);
        assert_eq!(desc.len(), 48);

        let filtered_c18 = filter_catalog(&desc, Domain::Listening, Some(18));
        let desc_c18_listening: Vec<&str> = filtered_c18
            .iter()
            .map(|s| s.test_key.as_str())
            .collect();
        assert_eq!(
            desc_c18_listening,
            vec!["C18_T1_L", "C18_T2_L", "C18_T3_L", "C18_T4_L"]
        );

        let asc = default_cambridge_catalog(BookSortOrder::Ascending);
        assert_eq!(asc.first().map(|s| s.test_key.as_str()), Some("C16_T1_L"));
        assert_eq!(asc.last().map(|s| s.test_key.as_str()), Some("C19_T4_W"));
        assert_eq!(desc.first().map(|s| s.test_key.as_str()), Some("C19_T1_L"));
        assert_eq!(desc.last().map(|s| s.test_key.as_str()), Some("C16_T4_W"));
    }

    #[test]
    fn preserves_c18_t1_w_single_task_edge_case() {
        let catalog = default_cambridge_catalog(BookSortOrder::Descending);
        let c18_t1_w = catalog
            .iter()
            .find(|s| s.test_key == "C18_T1_W")
            .expect("C18_T1_W must exist");
        assert_eq!(c18_t1_w.section_count, 1);
        assert_eq!(c18_t1_w.total_questions, 1);
        assert_eq!(suite_meta_copy(c18_t1_w), "1 Task · Task 1 Only");

        let c19_t1_w = catalog
            .iter()
            .find(|s| s.test_key == "C19_T1_W")
            .expect("C19_T1_W must exist");
        assert_eq!(c19_t1_w.section_count, 2);
        assert_eq!(c19_t1_w.total_questions, 2);
    }

    #[test]
    fn sorts_out_of_order_c18_summaries_correctly() {
        let mut unordered = vec![
            SuiteSummary {
                test_key: "C18_T2_R".to_string(),
                book: "Cambridge 18 Academy".to_string(),
                book_number: 18,
                test_number: 2,
                domain: Domain::Reading,
                total_questions: 40,
                section_count: 3,
            },
            SuiteSummary {
                test_key: "C18_T1_R".to_string(),
                book: "Cambridge 18 Academy".to_string(),
                book_number: 18,
                test_number: 1,
                domain: Domain::Reading,
                total_questions: 40,
                section_count: 3,
            },
        ];

        sort_suite_summaries(&mut unordered, BookSortOrder::Descending);
        assert_eq!(unordered[0].test_key, "C18_T1_R");
        assert_eq!(unordered[1].test_key, "C18_T2_R");
        assert_eq!(
            unordered[0].test_number.cmp(&unordered[1].test_number),
            Ordering::Less
        );
    }
}

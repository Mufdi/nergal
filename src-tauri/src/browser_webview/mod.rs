// Only the Linux layout host calls the engine-facing half of this module.
#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

pub mod bounds;
pub mod commands;
pub mod context_cache;
pub mod crash_budget;
pub mod create;
pub mod delivery;
pub mod edge_resize;
pub mod focus;
pub mod hardening;
pub mod hooks;
pub mod host;
pub mod key_filter;
#[cfg(target_os = "linux")]
pub mod layout_linux;
#[cfg(not(target_os = "linux"))]
pub mod layout_stub;
pub mod page_events;
pub mod policy;
pub mod profile;
pub mod registry;
pub mod visibility;

// The fake records every host call, and some recorded fields are asserted by no test. It stores
// whole creation specs, which the user scripts push past the large-variant threshold.
#[cfg(test)]
#[allow(dead_code, clippy::large_enum_variant)]
pub(crate) mod fake_host;

#[cfg(test)]
mod bounds_tests;
#[cfg(test)]
mod commands_tests;
#[cfg(test)]
mod coverage_tests;
#[cfg(test)]
mod crash_budget_tests;
#[cfg(test)]
mod create_tests;
#[cfg(test)]
mod dialog_focus_tests;
#[cfg(test)]
mod dialog_release_tests;
#[cfg(test)]
mod focus_tests;
#[cfg(test)]
mod hooks_tests;
#[cfg(test)]
mod key_filter_tests;
#[cfg(test)]
mod keyed_chord_tests;
#[cfg(test)]
mod lease_tests;
#[cfg(test)]
mod loading_follow_tests;
#[cfg(test)]
mod no_tauri_ipc_tests;
#[cfg(test)]
mod page_event_tests;
#[cfg(test)]
mod parked_rect_tests;
#[cfg(test)]
mod placement_tests;
#[cfg(test)]
mod policy_tests;
#[cfg(test)]
mod profile_confine_tests;
#[cfg(test)]
mod profile_tests;
#[cfg(test)]
mod registry_phase2_tests;
#[cfg(test)]
mod registry_tests;
#[cfg(test)]
mod review_fixes_api_tests;
#[cfg(test)]
mod review_fixes_r2_security_tests;
#[cfg(test)]
mod review_fixes_r2_tests;
#[cfg(test)]
mod review_fixes_r3_tests;
#[cfg(test)]
mod review_fixes_tests;
#[cfg(test)]
mod title_tests;
#[cfg(test)]
mod user_scripts_tests;
#[cfg(test)]
mod visibility_tests;

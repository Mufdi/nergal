// Unused until the commands are registered in `generate_handler!`.
#![allow(dead_code)]

pub mod bounds;
pub mod commands;
pub mod crash_budget;
pub mod create;
pub mod focus;
pub mod hooks;
pub mod host;
pub mod key_filter;
pub mod policy;
pub mod profile;
pub mod registry;
pub mod visibility;

#[cfg(test)]
mod fake_host;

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
mod focus_tests;
#[cfg(test)]
mod hooks_tests;
#[cfg(test)]
mod key_filter_tests;
#[cfg(test)]
mod page_event_tests;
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
mod visibility_tests;

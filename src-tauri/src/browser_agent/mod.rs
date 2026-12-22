pub mod access;
pub mod activity;
pub mod app_host;
pub mod calls;
pub mod commands;
pub mod dialogs;
#[cfg(target_os = "linux")]
pub mod engine_args;
pub mod engine_error;
#[cfg(target_os = "linux")]
pub mod engine_linux;
#[cfg(not(target_os = "linux"))]
pub mod engine_stub;
pub mod error;
pub mod hooks;
pub mod host;
pub mod key_spec;
pub mod lease_settle;
pub mod redact;
pub mod runner;
pub mod screenshot;
pub mod shape;
pub mod shared;
pub mod stop;
pub mod tabs;
pub mod tauri_commands;
pub mod tools;
pub mod uploads;

// The fake records every host call, and some recorded fields are asserted by no test.
#[cfg(test)]
#[allow(dead_code)]
pub(crate) mod fake_host;

#[cfg(test)]
pub(crate) mod recording_host;

#[cfg(test)]
pub(crate) mod engine_host;

#[cfg(test)]
pub(crate) mod drop_probe_host;

#[cfg(test)]
pub(crate) mod patch_host;

#[cfg(test)]
pub(crate) mod staged_host;

#[cfg(test)]
mod access_tests;
#[cfg(test)]
mod activity_tests;
#[cfg(test)]
mod commands_tests;
#[cfg(test)]
mod dialogs_tests;
#[cfg(test)]
#[cfg(target_os = "linux")]
mod engine_args_tests;
#[cfg(test)]
mod engine_stub_tests;
#[cfg(test)]
mod engine_tools_tests;
#[cfg(test)]
mod error_tests;
#[cfg(test)]
mod evaluate_step_tests;
#[cfg(test)]
mod hooks_tests;
#[cfg(test)]
mod inject_tests;
#[cfg(test)]
mod key_spec_tests;
#[cfg(test)]
mod lease_settle_tests;
#[cfg(test)]
mod no_os_input_tests;
#[cfg(test)]
mod popup_after_stop_tests;
#[cfg(test)]
mod redact_tests;
#[cfg(test)]
mod review_fixes_697_r1_tests;
#[cfg(test)]
mod review_fixes_697_r2_tests;
#[cfg(test)]
mod review_fixes_697_r3_tests;
#[cfg(test)]
mod review_fixes_698_r1_screenshot_tests;
#[cfg(test)]
mod review_fixes_698_r1_tests;
#[cfg(test)]
mod review_fixes_698_r1_uploads_tests;
#[cfg(test)]
mod review_fixes_698_r2_tests;
#[cfg(test)]
mod review_fixes_r12_tests;
#[cfg(test)]
mod review_fixes_r1_tests;
#[cfg(test)]
mod review_fixes_r2_security_tests;
#[cfg(test)]
mod review_fixes_r2_tests;
#[cfg(test)]
mod runtime_reason_tests;
#[cfg(test)]
mod screenshot_tests;
#[cfg(test)]
mod shape_tests;
#[cfg(test)]
mod stop_chord_tests;
#[cfg(test)]
mod tabs_tests;
#[cfg(test)]
mod upload_names_tests;
#[cfg(test)]
mod uploads_tests;
#[cfg(test)]
mod wait_evaluate_tests;

#[cfg(test)]
mod agent_exit_sec6_tests;

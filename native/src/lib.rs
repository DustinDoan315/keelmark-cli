pub mod builds;
pub mod diff;
pub mod engine;
pub mod licence;
pub mod project;
pub mod report;
pub mod rules;
pub mod scan;
pub const VERSION: &str = match option_env!("KEELMARK_VERSION") {
    Some(v) => v,
    None => env!("CARGO_PKG_VERSION"),
};

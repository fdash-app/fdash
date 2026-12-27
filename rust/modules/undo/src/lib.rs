//! Undo of finished jobs (ADR-0055): looks at what a job left and makes the plan that takes it back, with everything
//! that stays as it is and why. A module of the core (ADR-0056): the server alone knows it, by [`MODULE`]. What the
//! worker checks before each change belongs to jobs, not to this crate.

mod api;
mod rules;

#[cfg(test)]
mod tests;

use fdash_core_api::modules::{CoreModule, ModuleParts, ModuleRoute};

pub static MODULE: CoreModule = CoreModule {
    name: "undo",
    process: None,
    connect,
};

#[expect(
    clippy::unnecessary_wraps,
    reason = "a module may fail to start, this one has nothing that could"
)]
fn connect(parts: ModuleParts<'_>) -> Result<Vec<ModuleRoute>, String> {
    Ok(api::routes(parts.core))
}

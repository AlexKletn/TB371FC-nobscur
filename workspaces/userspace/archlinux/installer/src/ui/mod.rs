mod app;
mod assets;
mod components;
mod installation;
mod installation_progress;
mod l10n;
mod wifi_commands;

pub(crate) use app::run;
pub(crate) use installation::run as run_progress;

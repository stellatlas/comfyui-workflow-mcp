//! `sim/config.toml` is compiled in and parsed once,
//! so the settings loader, error wording and tool descriptions share one source.

use std::sync::OnceLock;

use super::messages::Messages;
use super::settings::{Descriptions, Settings};

pub(super) const CONFIG_TOML: &str = include_str!("../../../sim/config.toml");
pub(super) const ENV_TOML: &str = include_str!("../../../sim/env.toml");

fn settings() -> &'static Settings {
    static BUILTIN: OnceLock<Settings> = OnceLock::new();
    BUILTIN.get_or_init(|| toml::from_str(CONFIG_TOML).expect("sim/config.toml must parse"))
}

pub(super) fn messages() -> &'static Messages {
    &settings().messages
}

pub fn descriptions() -> &'static Descriptions {
    &settings().descriptions
}

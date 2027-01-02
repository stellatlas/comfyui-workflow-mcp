//! Runtime environment access for paths and `${VAR}` expansion.

#[cfg(test)]
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

const HOME: &str = "HOME";
const XDG_CONFIG_HOME: &str = "XDG_CONFIG_HOME";
const STELLATLAS_CONFIG_PATH: &str = "STELLATLAS_CONFIG_PATH";
const STELLATLAS_SHARE_PATH: &str = "STELLATLAS_SHARE_PATH";
const STELLATLAS_CACHE_PATH: &str = "STELLATLAS_CACHE_PATH";
const STELLATLAS_STATE_PATH: &str = "STELLATLAS_STATE_PATH";
const NAMESPACE: &str = "comfyui-workflow-mcp";

pub const STELLATLAS_ENV_VARS: [&str; 4] = [
    STELLATLAS_CONFIG_PATH,
    STELLATLAS_SHARE_PATH,
    STELLATLAS_CACHE_PATH,
    STELLATLAS_STATE_PATH,
];

pub(crate) enum RuntimeEnv {
    Process,
    #[cfg(test)]
    Map(BTreeMap<String, OsString>),
}

impl RuntimeEnv {
    pub(crate) fn process() -> Self {
        Self::Process
    }

    #[cfg(test)]
    pub(crate) fn empty() -> Self {
        Self::Map(BTreeMap::new())
    }

    #[cfg(test)]
    pub(crate) fn from_pairs<const N: usize, V: Into<OsString>>(pairs: [(&str, V); N]) -> Self {
        Self::Map(
            pairs
                .into_iter()
                .map(|(key, value)| (key.to_string(), value.into()))
                .collect(),
        )
    }

    fn var_os(&self, name: &str) -> Option<OsString> {
        match self {
            Self::Process => std::env::var_os(name),
            #[cfg(test)]
            Self::Map(map) => map.get(name).cloned(),
        }
    }

    pub(crate) fn var(&self, name: &str) -> Option<String> {
        self.var_os(name)?.into_string().ok()
    }

    fn non_empty(&self, name: &str) -> Option<String> {
        self.var(name).filter(|value| !value.is_empty())
    }

    pub(crate) fn home_dir(&self) -> Option<PathBuf> {
        // HOME is a path and does not need to be valid UTF-8.
        self.var_os(HOME)
            .filter(|home| !home.is_empty())
            .map(PathBuf::from)
    }

    pub(crate) fn config_file(&self, home: &Path) -> PathBuf {
        let base = self
            .non_empty(STELLATLAS_CONFIG_PATH)
            .map(PathBuf::from)
            .or_else(|| self.non_empty(XDG_CONFIG_HOME).map(PathBuf::from))
            .unwrap_or_else(|| home.join(".config"));
        base.join(NAMESPACE).join("config.toml")
    }

    pub(crate) fn stellatlas_share_dir(&self) -> Option<PathBuf> {
        self.non_empty(STELLATLAS_SHARE_PATH).map(namespaced)
    }

    pub(crate) fn stellatlas_output_dir(&self) -> Option<PathBuf> {
        self.non_empty(STELLATLAS_CACHE_PATH)
            .map(|base| namespaced(base).join("output"))
    }

    pub(crate) fn stellatlas_logs_dir(&self) -> Option<PathBuf> {
        self.non_empty(STELLATLAS_STATE_PATH)
            .map(|base| namespaced(base).join("logs"))
    }
}

fn namespaced(base: String) -> PathBuf {
    PathBuf::from(base).join(NAMESPACE)
}

pub fn home_dir() -> Option<PathBuf> {
    RuntimeEnv::process().home_dir()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn var_preserves_empty_values_and_filters_non_empty() {
        let env = RuntimeEnv::from_pairs([("SET", "value"), ("EMPTY", "")]);

        assert_eq!(env.var("SET").as_deref(), Some("value"));
        assert_eq!(env.var("EMPTY").as_deref(), Some(""));
        assert_eq!(env.var("MISSING"), None);
        assert_eq!(env.non_empty("EMPTY"), None);
        assert_eq!(env.non_empty("SET").as_deref(), Some("value"));
    }

    #[test]
    fn home_dir_requires_a_non_empty_utf8_or_non_utf8_path() {
        let env = RuntimeEnv::from_pairs([("HOME", "/home/test")]);
        assert_eq!(env.home_dir(), Some(PathBuf::from("/home/test")));

        let env = RuntimeEnv::from_pairs([("HOME", "")]);
        assert_eq!(env.home_dir(), None);
        assert_eq!(RuntimeEnv::empty().home_dir(), None);

        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStringExt;

            let home = OsString::from_vec(vec![b'/', 0xff]);
            let env = RuntimeEnv::from_pairs([("HOME", home.clone())]);

            assert_eq!(env.home_dir(), Some(PathBuf::from(home)));
            assert_eq!(env.var("HOME"), None);
        }
    }
}

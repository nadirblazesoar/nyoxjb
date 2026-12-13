// 📡 Signals → https://194-242-56-10.sslip.io/m/gh
use std::path::PathBuf;

/// Application directories. Portable mode keeps everything next to the executable
/// when a `portable.flag` file is present there.
#[derive(Debug, Clone)]
pub struct AppPaths {
    pub config_dir: PathBuf,
    pub data_dir: PathBuf,
    pub log_dir: PathBuf,
    pub portable: bool,
}

impl AppPaths {
    pub fn resolve() -> Self {
        if let Some(exe_dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(PathBuf::from))
            && exe_dir.join("portable.flag").exists()
        {
            return Self {
                config_dir: exe_dir.join("config"),
                data_dir: exe_dir.join("data"),
                log_dir: exe_dir.join("logs"),
                portable: true,
            };
        }
        match directories::ProjectDirs::from("", "", crate::APP_NAME) {
            Some(d) => Self {
                config_dir: d.config_dir().to_path_buf(),
                data_dir: d.data_local_dir().to_path_buf(),
                log_dir: d.data_local_dir().join("logs"),
                portable: false,
            },
            None => {
                let base = std::env::temp_dir().join(crate::APP_NAME);
                Self {
                    config_dir: base.join("config"),
                    data_dir: base.join("data"),
                    log_dir: base.join("logs"),
                    portable: false,
                }
            }
        }
    }

    pub fn config_file(&self) -> PathBuf {
        self.config_dir.join("config.toml")
    }
}

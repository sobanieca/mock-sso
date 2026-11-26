//! Where mock-sso keeps its files: `~/.mock-sso`, next to the `bin` folder
//! that `install.sh` installs the binary to.

use std::path::PathBuf;

pub fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .filter(|home| !home.is_empty())
        .map(PathBuf::from)
}

pub fn data_dir() -> Option<PathBuf> {
    home_dir().map(|home| home.join(".mock-sso"))
}

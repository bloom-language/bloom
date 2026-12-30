// Local configuration storage.
pub struct Config {
    pub path: String,
}

impl Config {
    /// Load the configuration at the given path.
    #[must_use]
    pub fn load(path: String) -> Self {
        Self { path }
    }
}

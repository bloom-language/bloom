// Local configuration storage.
pub struct Config {
    pub path: String,
}

impl Config {
    /// Load the configuration at the given path.
    ///
    /// :::{bloom}
    /// req explicit_path {
    ///     ''Use the path supplied by the caller.''
    /// }
    /// :::
    #[must_use]
    pub fn load(path: String) -> Self {
        Self { path }
    }
}

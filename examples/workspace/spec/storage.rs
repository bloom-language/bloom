// Local configuration storage.
pub struct Config {
    pub path: String,
}

impl Config {
    pub fn load(path: String) -> Self {
        Self { path }
    }
}

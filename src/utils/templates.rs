/// Where templates are downloaded from. `GITCRAFT_TEMPLATES_URL` points at another
/// copy of the `templates/` folder, such as a fork or mirror.
pub fn base_url() -> String {
    std::env::var("GITCRAFT_TEMPLATES_URL").unwrap_or_else(|_| {
        "https://raw.githubusercontent.com/Byte-Barn/gitcraft/main/templates".to_string()
    })
}

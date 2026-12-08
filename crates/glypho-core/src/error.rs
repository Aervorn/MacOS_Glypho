use std::path::PathBuf;

/// Erreurs du cœur. Le message est en anglais technique : l'interface traduit les cas
/// qu'elle connaît (par leur code, voir [`Error::code`]) et affiche le reste tel quel.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("invalid JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("unsupported format: {0}")]
    UnsupportedFormat(String),
    #[error("cannot read image: {0}")]
    Decode(String),
    #[error("cannot write image: {0}")]
    Encode(String),
    #[error("icon not found: {0}")]
    IconNotFound(String),
    #[error("tag not found: {0}")]
    TagNotFound(String),
    #[error("saved search not found: {0}")]
    SearchNotFound(String),
    #[error("a tag cannot be moved into itself or one of its sub-tags")]
    TagCycle,
    #[error("not a Glypho library: {}", .0.display())]
    NotALibrary(PathBuf),
    #[error("library made by a newer version of Glypho (format {0})")]
    NewerLibrary(u32),
    #[error("empty name")]
    EmptyName,
}

impl Error {
    /// Code stable, traduit par l'interface (`errors.<code>` dans les fichiers de langue).
    pub fn code(&self) -> &'static str {
        match self {
            Error::Io(_) => "io",
            Error::Json(_) => "json",
            Error::UnsupportedFormat(_) => "unsupportedFormat",
            Error::Decode(_) => "decode",
            Error::Encode(_) => "encode",
            Error::IconNotFound(_) => "iconNotFound",
            Error::TagNotFound(_) => "tagNotFound",
            Error::SearchNotFound(_) => "searchNotFound",
            Error::TagCycle => "tagCycle",
            Error::NotALibrary(_) => "notALibrary",
            Error::NewerLibrary(_) => "newerLibrary",
            Error::EmptyName => "emptyName",
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;

use std::collections::HashMap;
use std::io;

/// Where the main deck and its `*INCLUDE` files are read from, by name.
#[derive(Debug, Clone)]
pub struct DeckSource(Files);

#[derive(Debug, Clone)]
enum Files {
    FileSystem,
    InMemory(HashMap<String, String>),
}

impl DeckSource {
    /// Files, with names relative to the working directory, as in ccx.
    pub fn file_system() -> Self {
        DeckSource(Files::FileSystem)
    }

    /// Deck texts held in memory, from `(name, text)` pairs.
    pub fn in_memory<N: Into<String>, T: Into<String>>(
        files: impl IntoIterator<Item = (N, T)>,
    ) -> Self {
        DeckSource(Files::InMemory(
            files
                .into_iter()
                .map(|(name, text)| (name.into(), text.into()))
                .collect(),
        ))
    }

    pub(crate) fn read(&self, name: &str) -> io::Result<String> {
        match &self.0 {
            Files::FileSystem => std::fs::read_to_string(name),
            Files::InMemory(files) => files.get(name).cloned().ok_or_else(|| {
                io::Error::new(io::ErrorKind::NotFound, "not in the in-memory deck source")
            }),
        }
    }
}

use std::fmt;

/// Every failure ends the run with a message on stderr and a non-zero exit code.
#[derive(Debug)]
pub enum Error {
    /// Problem in the input deck, located at a 1-based line of the (stripped) deck.
    Input {
        line: usize,
        card: String,
        message: String,
    },
    Io(String),
    Singular(String),
    Model(String),
}

impl Error {
    pub fn input(line: usize, card: &str, message: impl Into<String>) -> Self {
        Error::Input {
            line,
            card: card.to_string(),
            message: message.into(),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Input {
                line,
                card,
                message,
            } => {
                write!(
                    f,
                    "*ERROR reading input, line {line}: {message}\n  card: {card}"
                )
            }
            Error::Io(message) => write!(f, "*ERROR: {message}"),
            Error::Singular(message) => write!(f, "*ERROR in solver: {message}"),
            Error::Model(message) => write!(f, "*ERROR in model: {message}"),
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;

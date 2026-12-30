use std::{fmt, io::Error as IoError, result::Result as StdResult};

/// Possible errors returned by prompts.
#[derive(Debug)]
pub enum Error {
    /// Error while executing IO operations.
    IO(IoError),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::IO(io) => write!(f, "IO error: {}", io),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::IO(err) => Some(err),
        }
    }
}

impl From<IoError> for Error {
    fn from(err: IoError) -> Self {
        Self::IO(err)
    }
}

/// Result type where errors are of type [Error](enum@Error).
pub type Result<T = ()> = StdResult<T, Error>;

impl From<Error> for IoError {
    fn from(value: Error) -> Self {
        match value {
            Error::IO(err) => err,
            // If other error types are added in the future:
            // err => IoError::new(std::io::ErrorKind::Other, err),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Error;
    use std::{error::Error as _, io};

    #[test]
    fn io_error_is_available_in_the_source_chain() {
        let err = Error::from(io::Error::new(
            io::ErrorKind::NotConnected,
            "not a terminal",
        ));
        let source = err
            .source()
            .expect("I/O error should be preserved as the source");
        let source = source.downcast_ref::<io::Error>().unwrap();
        assert_eq!(source.kind(), io::ErrorKind::NotConnected);
        assert_eq!(source.to_string(), "not a terminal");
        assert!(source.source().is_none());
    }
}

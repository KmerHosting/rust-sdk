//! Errors of the client.

use std::fmt;

/// What can go wrong with a call.
#[derive(Debug)]
pub enum Error {
    /// The API answered with an error: its status, code, message and request id.
    Api {
        status: u16,
        code: String,
        message: String,
        request_id: Option<String>,
        /// Seconds to wait before retrying, from the `Retry-After` header of a `429` (for example
        /// `operation_quota_exceeded`, when an operation's quota for the account is used up).
        retry_after: Option<u64>,
    },
    /// No API key: set `KMERHOSTING_API_KEY` or pass one to [`crate::Client::new`].
    MissingApiKey,
    /// No operation has this name or `operationId`.
    UnknownOperation(String),
    /// A path parameter of the operation was not given.
    MissingParameter { operation: String, parameter: String },
    /// A required body field of the operation was not given.
    MissingField { operation: String, field: String },
    /// The base URL or a built URL is not valid.
    InvalidUrl(String),
    /// The request could not be sent or the answer read.
    Http(reqwest::Error),
    /// The answer was not the JSON the call expected.
    Decode(String),
}

impl Error {
    /// The HTTP status of an API error.
    pub fn status(&self) -> Option<u16> {
        match self {
            Error::Api { status, .. } => Some(*status),
            _ => None,
        }
    }

    /// The API's error code, such as `insufficient_scope`, `insufficient_credit`,
    /// `free_plan_dashboard_only` or `operation_quota_exceeded`.
    pub fn code(&self) -> Option<&str> {
        match self {
            Error::Api { code, .. } => Some(code),
            _ => None,
        }
    }

    /// Seconds to wait before retrying, when the API sent `Retry-After` (on a `429`).
    pub fn retry_after(&self) -> Option<u64> {
        match self {
            Error::Api { retry_after, .. } => *retry_after,
            _ => None,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Api {
                status,
                code,
                message,
                request_id,
                ..
            } => {
                write!(f, "{message} ({code}, HTTP {status}")?;
                if let Some(id) = request_id {
                    write!(f, ", request {id}")?;
                }
                write!(f, ")")
            }
            Error::MissingApiKey => write!(f, "Set KMERHOSTING_API_KEY or pass an API key to the client."),
            Error::UnknownOperation(name) => write!(f, "No KmerHosting API operation is named {name}."),
            Error::MissingParameter { operation, parameter } => write!(f, "{operation} needs the path parameter {parameter}."),
            Error::MissingField { operation, field } => write!(f, "{operation} needs the field {field}."),
            Error::InvalidUrl(url) => write!(f, "Invalid URL: {url}"),
            Error::Http(error) => write!(f, "The request failed: {error}"),
            Error::Decode(message) => write!(f, "Unexpected answer: {message}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Http(error) => Some(error),
            _ => None,
        }
    }
}

impl From<reqwest::Error> for Error {
    fn from(error: reqwest::Error) -> Self {
        Error::Http(error)
    }
}

pub type Result<T> = std::result::Result<T, Error>;

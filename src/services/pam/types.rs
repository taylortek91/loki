use std::fmt;

/// what a message from PAM is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PamMessageKind {
    /// something to tell the user.
    Info,

    /// something went wrong.
    Error,

    /// a question waiting for an answer, `visible` false when it must not be echoed.
    Prompt {
        /// false for a password, which is not echoed.
        visible: bool,
    },
}

/// one message PAM sent while checking a password.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PamMessage {
    pub(super) id: u64,
    pub(super) text: String,
    pub(super) kind: PamMessageKind,
}

impl PamMessage {
    /// what the answer has to name to reply to this message.
    pub fn id(&self) -> u64 {
        self.id
    }
    /// what it says.
    pub fn text(&self) -> &str {
        &self.text
    }
    /// what it is for.
    pub fn kind(&self) -> PamMessageKind {
        self.kind
    }
}

/// how an authentication ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PamResult {
    /// the password was accepted.
    Success,

    /// the password was wrong, or the user refused.
    Rejected(PamError),

    /// it was called off before it ended.
    Aborted,

    /// it could not be done at all.
    Error(PamError),
}

/// why an authentication did not happen, or failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PamError {
    /// one authentication is already running.
    Busy,

    /// the prompt this answers is not waiting anymore.
    NoPrompt,

    /// the answer had the wrong kind for the field named.
    InvalidInput(&'static str),

    /// the user it would check for is not known.
    UserUnavailable,

    /// PAM changed which user is authenticated partway.
    UserChanged,

    /// the thread doing the check failed, with its message.
    Worker(String),

    /// PAM itself refused, with its own code and message.
    Native {
        /// PAM's own error code.
        code: i32,
        /// what it says it means.
        message: String,
    },
}

impl fmt::Display for PamError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Busy => f.write_str("authentication is already running"),
            Self::NoPrompt => f.write_str("this prompt is not waiting for a response"),
            Self::InvalidInput(field) => write!(f, "invalid PAM {field}"),
            Self::UserUnavailable => f.write_str("USER is not set or is not valid text"),
            Self::UserChanged => f.write_str("PAM changed the authenticated user"),
            Self::Worker(message) => write!(f, "PAM worker: {message}"),
            Self::Native { code, message } => write!(f, "PAM error {code}: {message}"),
        }
    }
}

impl std::error::Error for PamError {}

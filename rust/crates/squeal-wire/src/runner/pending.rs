use crate::{Call, ClientError, WireError};
use squeal_json::Value;
use std::time::Instant;

type Decode<T> = Box<dyn FnOnce(Value) -> Result<T, WireError> + Send>;

/// One submitted call. Dropping this neither cancels it nor removes its deadline.
#[must_use]
pub struct Pending<T> {
    call: Call,
    decode: Option<Decode<T>>,
}

impl<T> Pending<T> {
    pub(super) fn new(
        call: Call,
        decode: impl FnOnce(Value) -> Result<T, WireError> + Send + 'static,
    ) -> Self {
        Self {
            call,
            decode: Some(Box::new(decode)),
        }
    }

    pub fn id(&self) -> i64 {
        self.call.id()
    }
    pub fn deadline(&self) -> Instant {
        self.call.deadline()
    }

    /// The host has answered, and only what the run left behind still ends.
    pub fn answered(&self) -> bool {
        self.call.answered()
    }

    /// Nonblocking. Discard the handle after the first Some, including a loss.
    pub fn try_take(&mut self) -> Option<Result<T, ClientError>> {
        let reply = self.call.try_take()?;
        let decode = self.decode.take()?;
        Some(reply.and_then(|v| decode(v).map_err(Into::into)))
    }

    /// Only wait when no hook needs servicing on this thread.
    pub fn wait(self) -> Result<T, ClientError> {
        let decode = self
            .decode
            .ok_or_else(|| ClientError::Invalid("reply already taken".into()))?;
        Ok(decode(self.call.wait()?)?)
    }
}

const MAX_KEY_SIZE: usize = 255;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct IdempotencyKey(String);

#[derive(Debug, PartialEq, Eq)]
pub enum IdempotencyKeyError {
    Empty,
    TooLong,
}

impl IdempotencyKey {
    pub fn new(value: String) -> Result<Self, IdempotencyKeyError> {
        if value.len() > MAX_KEY_SIZE {
            return Err(IdempotencyKeyError::TooLong);
        }

        if value.trim().is_empty() {
            return Err(IdempotencyKeyError::Empty);
        }

        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

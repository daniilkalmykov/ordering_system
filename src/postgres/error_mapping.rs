use crate::{RepositoryError, TransactionError};

pub(crate) fn map_sqlx_error(error: sqlx::Error) -> RepositoryError {
    match error {
        sqlx::Error::ColumnDecode { .. } | sqlx::Error::Decode(_) => RepositoryError::InvalidData,

        sqlx::Error::Database(error)
            if matches!(error.code().as_deref(), Some("40001" | "40P01")) =>
        {
            RepositoryError::Conflict
        }

        sqlx::Error::Database(error)
            if error.is_foreign_key_violation() || error.is_check_violation() =>
        {
            RepositoryError::InvalidData
        }

        _ => RepositoryError::StorageFailure,
    }
}

pub(crate) fn map_commit_error(error: sqlx::Error) -> TransactionError {
    match error {
        sqlx::Error::Database(error) => match error.code().as_deref() {
            Some("40001" | "40P01") => TransactionError::Conflict,

            Some(code) if code.starts_with("23") => TransactionError::CommitFailed,

            _ => TransactionError::CommitOutcomeUnknown,
        },

        _ => TransactionError::CommitOutcomeUnknown,
    }
}

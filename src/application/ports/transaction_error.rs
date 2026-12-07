#[derive(Debug, PartialEq, Eq)]
pub enum TransactionError {
    BeginFailed,
    CommitFailed,
    RollbackFailed,
    Conflict,
    CommitOutcomeUnknown,
}

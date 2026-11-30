#[derive(Debug, PartialEq, Eq)]
pub enum RepositoryError {
    NotFound,
    AlreadyExists,
    Conflict,
    StorageFailure,
    InvalidData,
}

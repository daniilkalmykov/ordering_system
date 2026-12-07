use super::UnitOfWork;

pub trait Database {
    type Transaction<'a>: UnitOfWork
    where
        Self: 'a;

    fn begin(&mut self) -> Self::Transaction<'_>;
}

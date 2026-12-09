use ordering_system::{Database, InMemoryDatabase, UnitOfWork};

async fn rollback_after_commit() {
    let mut database = InMemoryDatabase::new();
    let transaction = database.begin().await.unwrap();

    transaction.commit().await.unwrap();
    transaction.rollback().await.unwrap();
}

fn main() {}

use ordering_system::{Database, InMemoryDatabase, UnitOfWork};

async fn get_repo_after_rollback() {
    let mut database = InMemoryDatabase::new();
    let mut transaction = database.begin().await.unwrap();

    transaction.rollback().await.unwrap();
    let _repo = transaction.stocks();
}

fn main() {}

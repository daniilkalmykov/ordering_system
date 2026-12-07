use ordering_system::{Database, InMemoryDatabase, UnitOfWork};

async fn commit_twice() {
    let mut database = InMemoryDatabase::new();
    let transaction = database.begin();

    transaction.commit().await.unwrap();
    transaction.commit().await.unwrap();
}

fn main() {}

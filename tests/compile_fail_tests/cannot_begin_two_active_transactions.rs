use ordering_system::{Database, InMemoryDatabase, UnitOfWork};

async fn two_active_transactions() {
    let mut database = InMemoryDatabase::new();

    let transaction_1 = database.begin().await.unwrap();
    let transaction_2 = database.begin().await.unwrap();

    transaction_1.commit().await.unwrap();
    transaction_2.commit().await.unwrap();
}

fn main() {}

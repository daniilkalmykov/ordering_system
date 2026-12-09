use ordering_system::{Database, InMemoryDatabase, ProductId, Stock, StockRepository, UnitOfWork};

async fn repo_after_commit() {
    let mut database = InMemoryDatabase::new();
    let mut transaction = database.begin().await.unwrap();

    let repo = transaction.stocks();

    transaction.commit().await.unwrap();

    repo.update(Stock::new(ProductId::new(), 10)).await.unwrap();
}

fn main() {}

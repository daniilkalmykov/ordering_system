use sqlx::PgPool;

use crate::PostgresDatabase;

#[derive(Clone)]
pub struct AppState {
    pool: PgPool,
}

impl AppState {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub fn database(&self) -> PostgresDatabase {
        PostgresDatabase::from_pool(self.pool.clone())
    }
}

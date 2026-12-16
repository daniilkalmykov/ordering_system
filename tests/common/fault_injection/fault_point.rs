#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FaultPoint {
    Begin,
    Commit,

    ProductFindById,
    ProductFindAll,
    ProductInsert,
    ProductUpdate,

    StockFindByProductId,
    StockInsert,
    StockUpdate,

    OrderFindById,
    OrderInsert,
    OrderUpdate,
}

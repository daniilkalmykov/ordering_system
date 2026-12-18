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

#[derive(Debug, Clone, Copy)]
pub enum CommitFault {
    Failed,
    OutcomeUnknownBeforeApply,
    OutcomeUnknownAfterApply,
}

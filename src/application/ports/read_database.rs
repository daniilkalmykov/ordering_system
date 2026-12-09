use crate::{OrderReader, ProductReader, StockReader};

pub trait ReadDatabase {
    type Products: ProductReader;
    type Stocks: StockReader;
    type Orders: OrderReader;

    fn product_reader(&self) -> &Self::Products;
    fn stock_reader(&self) -> &Self::Stocks;
    fn order_reader(&self) -> &Self::Orders;
}

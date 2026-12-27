use std::time::Duration;

use crate::OrderId;

pub(super) const RETRY_DELAYS_MS: [u64; 2] = [5, 10];

pub(super) trait RetryableOrderAction {
    type Error;

    async fn execute_once(&mut self, order_id: OrderId) -> Result<(), Self::Error>;

    fn is_conflict(err: &Self::Error) -> bool;

    async fn execute_with_retry(&mut self, order_id: OrderId) -> Result<(), Self::Error> {
        for delay_ms in RETRY_DELAYS_MS {
            match self.execute_once(order_id).await {
                Err(err) if Self::is_conflict(&err) => {
                    tokio::time::sleep(Duration::from_millis(delay_ms)).await;
                }
                result => return result,
            }
        }

        self.execute_once(order_id).await
    }
}

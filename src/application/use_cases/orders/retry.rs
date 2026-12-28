use std::time::Duration;

use crate::OrderId;

pub(super) const RETRY_DELAYS_MS: [u64; 2] = [5, 10];

pub(super) trait RetryableOrderAction {
    type Error;

    const OPERATION: &'static str;

    async fn execute_once(&mut self, order_id: OrderId) -> Result<(), Self::Error>;

    fn is_conflict(err: &Self::Error) -> bool;

    async fn execute_with_retry(&mut self, order_id: OrderId) -> Result<(), Self::Error> {
        for (index, delay_ms) in RETRY_DELAYS_MS.into_iter().enumerate() {
            match self.execute_once(order_id).await {
                Err(err) if Self::is_conflict(&err) => {
                    tracing::warn!(
                        operation = Self::OPERATION,
                        attempt = index + 1,
                        delay_ms = delay_ms,
                        "Transaction conflict, retrying"
                    );
                    tokio::time::sleep(Duration::from_millis(delay_ms)).await;
                }
                result => return result,
            }
        }

        let result = self.execute_once(order_id).await;

        if result.as_ref().is_err_and(Self::is_conflict) {
            tracing::warn!(
                operation = Self::OPERATION,
                attempt = RETRY_DELAYS_MS.len() + 1,
                "Transaction conflict, retries exhausted"
            );
        }

        result
    }
}

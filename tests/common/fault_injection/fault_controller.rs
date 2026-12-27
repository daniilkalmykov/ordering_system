use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use ordering_system::{OrderId, ProductId, RepositoryError};

use crate::common::CommitFault;

use super::FaultPoint;

#[derive(Debug, Clone, Default)]
pub struct FaultController {
    state: Arc<Mutex<FaultState>>,
}

#[allow(dead_code)]
impl FaultController {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn fail_on(&self, point: FaultPoint, occurrence: usize) {
        assert!(occurrence != 0);

        let mut lock = self.state.lock().unwrap();

        lock.faults.insert(
            point,
            FaultRule {
                occurrences: vec![occurrence],
                action: FaultAction::Fail,
            },
        );
    }

    pub fn fail_commit_on(&self, occurrence: usize, commit_fault: CommitFault) {
        assert!(occurrence != 0);

        let mut lock = self.state.lock().unwrap();

        lock.faults.insert(
            FaultPoint::Commit,
            FaultRule {
                occurrences: vec![occurrence],
                action: FaultAction::Commit(commit_fault),
            },
        );
    }

    // Each occurrence is a one-based call number at this fault point.
    // Conflict models an aborted attempt, never an ambiguous commit.
    pub fn conflict_on(&self, point: FaultPoint, occurrences: &[usize]) {
        assert!(matches!(
            point,
            FaultPoint::StockUpdate | FaultPoint::Commit | FaultPoint::OrderClaimKey
        ));
        assert!(!occurrences.is_empty() && !occurrences.contains(&0));
        self.state.lock().unwrap().faults.insert(
            point,
            FaultRule {
                occurrences: occurrences.to_vec(),
                action: FaultAction::Conflict,
            },
        );
    }

    pub fn on_stock_update(&self, product: ProductId) -> Result<(), RepositoryError> {
        self.state.lock().unwrap().stock_updates.push(product);
        match self.register_call(FaultPoint::StockUpdate) {
            Some(FaultAction::Conflict) => Err(RepositoryError::Conflict),
            Some(_) => Err(RepositoryError::StorageFailure),
            None => Ok(()),
        }
    }

    pub fn stock_updates(&self) -> Vec<ProductId> {
        self.state.lock().unwrap().stock_updates.clone()
    }

    pub fn should_fail(&self, point: FaultPoint) -> bool {
        self.register_call(point).is_some()
    }

    pub fn on_commit(&self) -> Option<CommitFault> {
        match self.register_call(FaultPoint::Commit) {
            Some(FaultAction::Conflict) => Some(CommitFault::Conflict),
            Some(FaultAction::Fail) => Some(CommitFault::Failed),
            Some(FaultAction::Commit(fault)) => Some(fault),
            None => None,
        }
    }

    pub fn call_count(&self, point: FaultPoint) -> usize {
        let lock = self.state.lock().unwrap();

        lock.call_counts.get(&point).copied().unwrap_or(0)
    }

    pub fn record_order_insert_attempt(&self, order_id: OrderId) {
        self.state
            .lock()
            .unwrap()
            .order_insert_attempts
            .push(order_id);
    }

    pub fn order_insert_attempts(&self) -> Vec<OrderId> {
        self.state.lock().unwrap().order_insert_attempts.clone()
    }

    pub fn reset(&self) {
        let mut lock = self.state.lock().unwrap();

        *lock = FaultState::default();
    }

    pub fn on_order_claim_key(&self) -> Result<(), RepositoryError> {
        match self.register_call(FaultPoint::OrderClaimKey) {
            Some(FaultAction::Conflict) => Err(RepositoryError::Conflict),
            Some(_) => Err(RepositoryError::StorageFailure),
            None => Ok(()),
        }
    }

    fn register_call(&self, point: FaultPoint) -> Option<FaultAction> {
        let mut lock = self.state.lock().unwrap();

        let call_count = lock.call_counts.entry(point).or_default();

        *call_count += 1;

        let call_count = *call_count;

        let rule = lock.faults.get(&point)?;

        if rule.occurrences.contains(&call_count) {
            return Some(rule.action);
        }

        None
    }
}

#[derive(Debug, Default)]
struct FaultState {
    call_counts: HashMap<FaultPoint, usize>,
    faults: HashMap<FaultPoint, FaultRule>,
    order_insert_attempts: Vec<OrderId>,
    stock_updates: Vec<ProductId>,
}

#[derive(Debug, Clone, Copy)]
enum FaultAction {
    Fail,
    Conflict,
    Commit(CommitFault),
}

#[derive(Debug)]
struct FaultRule {
    occurrences: Vec<usize>,
    action: FaultAction,
}

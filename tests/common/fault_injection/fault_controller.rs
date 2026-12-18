use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use ordering_system::OrderId;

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
                occurrence,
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
                occurrence,
                action: FaultAction::Commit(commit_fault),
            },
        );
    }

    pub fn should_fail(&self, point: FaultPoint) -> bool {
        self.register_call(point).is_some()
    }

    pub fn on_commit(&self) -> Option<CommitFault> {
        match self.register_call(FaultPoint::Commit) {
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

    fn register_call(&self, point: FaultPoint) -> Option<FaultAction> {
        let mut lock = self.state.lock().unwrap();

        let call_count = lock.call_counts.entry(point).or_default();

        *call_count += 1;

        let call_count = *call_count;

        let rule = match lock.faults.get(&point) {
            Some(rule) => rule,
            None => return None,
        };

        if call_count == rule.occurrence {
            return Some(rule.action);
        }

        return None;
    }
}

#[derive(Debug, Default)]
struct FaultState {
    call_counts: HashMap<FaultPoint, usize>,
    faults: HashMap<FaultPoint, FaultRule>,
    order_insert_attempts: Vec<OrderId>,
}

#[derive(Debug, Clone, Copy)]
enum FaultAction {
    Fail,
    Commit(CommitFault),
}

#[derive(Debug, Clone, Copy)]
struct FaultRule {
    occurrence: usize,
    action: FaultAction,
}

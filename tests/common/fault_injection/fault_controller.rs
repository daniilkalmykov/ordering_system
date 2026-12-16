use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use super::FaultPoint;

#[derive(Debug, Clone, Default)]
pub struct FaultController {
    state: Arc<Mutex<FaultState>>,
}

impl FaultController {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn fail_on(&self, point: FaultPoint, occurrence: usize) {
        assert!(occurrence != 0);

        let mut lock = self.state.lock().unwrap();

        lock.faults.insert(point, occurrence);
    }

    pub fn should_fail(&self, point: FaultPoint) -> bool {
        let mut lock = self.state.lock().unwrap();

        let call_count = lock.call_counts.entry(point).or_default();

        *call_count += 1;

        let call_count = *call_count;

        let value = match lock.faults.get(&point) {
            Some(value) => value.clone(),
            None => return false,
        };

        call_count == value
    }

    pub fn call_count(&self, point: FaultPoint) -> usize {
        let lock = self.state.lock().unwrap();

        lock.call_counts.get(&point).copied().unwrap_or(0)
    }

    pub fn reset(&self) {
        let mut lock = self.state.lock().unwrap();

        *lock = FaultState::default();
    }
}

#[derive(Debug, Default)]
struct FaultState {
    call_counts: HashMap<FaultPoint, usize>,
    faults: HashMap<FaultPoint, usize>,
}

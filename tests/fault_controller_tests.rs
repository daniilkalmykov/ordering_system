use crate::common::{FaultController, FaultPoint};

mod common;

#[test]
fn no_faults_by_default() {
    let controller = FaultController::new();

    assert_eq!(controller.call_count(FaultPoint::StockUpdate), 0);

    assert!(!controller.should_fail(FaultPoint::StockUpdate));

    assert_eq!(controller.call_count(FaultPoint::StockUpdate), 1);
}

#[test]
fn fail_on_first_call() {
    let controller = FaultController::new();

    controller.fail_on(FaultPoint::StockUpdate, 1);

    assert!(controller.should_fail(FaultPoint::StockUpdate));
    assert!(!controller.should_fail(FaultPoint::StockUpdate));

    assert_eq!(controller.call_count(FaultPoint::StockUpdate), 2);
}

#[test]
fn fail_on_second_call() {
    let controller = FaultController::new();

    controller.fail_on(FaultPoint::StockUpdate, 2);

    assert!(!controller.should_fail(FaultPoint::StockUpdate));
    assert!(controller.should_fail(FaultPoint::StockUpdate));
    assert!(!controller.should_fail(FaultPoint::StockUpdate));

    assert_eq!(controller.call_count(FaultPoint::StockUpdate), 3);
}

#[test]
fn fault_triggers_only_once() {
    let controller = FaultController::new();

    controller.fail_on(FaultPoint::StockUpdate, 2);

    assert!(!controller.should_fail(FaultPoint::StockUpdate));
    assert!(controller.should_fail(FaultPoint::StockUpdate));
    assert!(!controller.should_fail(FaultPoint::StockUpdate));
    assert!(!controller.should_fail(FaultPoint::StockUpdate));

    assert_eq!(controller.call_count(FaultPoint::StockUpdate), 4);
}

#[test]
fn fault_points_have_independent_counters() {
    let controller = FaultController::new();

    controller.fail_on(FaultPoint::StockUpdate, 3);
    controller.fail_on(FaultPoint::OrderUpdate, 2);

    assert!(!controller.should_fail(FaultPoint::StockUpdate));
    assert!(!controller.should_fail(FaultPoint::StockUpdate));
    assert!(controller.should_fail(FaultPoint::StockUpdate));

    assert!(!controller.should_fail(FaultPoint::OrderUpdate));
    assert!(controller.should_fail(FaultPoint::OrderUpdate));

    assert_eq!(controller.call_count(FaultPoint::StockUpdate), 3);
    assert_eq!(controller.call_count(FaultPoint::OrderUpdate), 2);
}

#[test]
fn reset_clears_faults_and_counters() {
    let controller = FaultController::new();

    controller.fail_on(FaultPoint::OrderUpdate, 2);

    assert!(!controller.should_fail(FaultPoint::OrderUpdate));

    controller.reset();

    assert_eq!(controller.call_count(FaultPoint::OrderUpdate), 0);

    assert!(!controller.should_fail(FaultPoint::OrderUpdate));
    assert!(!controller.should_fail(FaultPoint::OrderUpdate));
    assert!(!controller.should_fail(FaultPoint::OrderUpdate));

    assert_eq!(controller.call_count(FaultPoint::OrderUpdate), 3);
}

#[test]
fn multiple_faults_can_be_configured() {
    let controller = FaultController::new();

    controller.fail_on(FaultPoint::OrderUpdate, 2);
    controller.fail_on(FaultPoint::StockUpdate, 3);
    controller.fail_on(FaultPoint::ProductUpdate, 4);

    assert!(!controller.should_fail(FaultPoint::OrderUpdate));
    assert!(!controller.should_fail(FaultPoint::StockUpdate));
    assert!(!controller.should_fail(FaultPoint::ProductUpdate));

    assert!(controller.should_fail(FaultPoint::OrderUpdate));
    assert!(!controller.should_fail(FaultPoint::StockUpdate));
    assert!(!controller.should_fail(FaultPoint::ProductUpdate));

    assert!(!controller.should_fail(FaultPoint::OrderUpdate));
    assert!(controller.should_fail(FaultPoint::StockUpdate));
    assert!(!controller.should_fail(FaultPoint::ProductUpdate));

    assert!(!controller.should_fail(FaultPoint::OrderUpdate));
    assert!(!controller.should_fail(FaultPoint::StockUpdate));
    assert!(controller.should_fail(FaultPoint::ProductUpdate));

    assert_eq!(controller.call_count(FaultPoint::OrderUpdate), 4);
    assert_eq!(controller.call_count(FaultPoint::StockUpdate), 4);
    assert_eq!(controller.call_count(FaultPoint::ProductUpdate), 4);
}

#[test]
fn cloned_controller_shares_state() {
    let controller = FaultController::new();
    let cloned = controller.clone();

    controller.fail_on(FaultPoint::OrderUpdate, 2);

    assert!(!cloned.should_fail(FaultPoint::OrderUpdate));
    assert!(controller.should_fail(FaultPoint::OrderUpdate));

    assert_eq!(cloned.call_count(FaultPoint::OrderUpdate), 2);

    cloned.reset();

    assert_eq!(controller.call_count(FaultPoint::OrderUpdate), 0);
}

#[test]
#[should_panic]
fn fail_on_zero_panics() {
    let controller = FaultController::new();

    controller.fail_on(FaultPoint::OrderUpdate, 0);
}

#[test]
fn reconfiguring_fault_preserves_call_count() {
    let controller = FaultController::new();

    controller.fail_on(FaultPoint::OrderUpdate, 4);

    assert!(!controller.should_fail(FaultPoint::OrderUpdate));
    assert!(!controller.should_fail(FaultPoint::OrderUpdate));

    assert_eq!(controller.call_count(FaultPoint::OrderUpdate), 2);

    controller.fail_on(FaultPoint::OrderUpdate, 5);

    assert_eq!(controller.call_count(FaultPoint::OrderUpdate), 2);

    assert!(!controller.should_fail(FaultPoint::OrderUpdate));
    assert!(!controller.should_fail(FaultPoint::OrderUpdate));
    assert!(controller.should_fail(FaultPoint::OrderUpdate));
    assert!(!controller.should_fail(FaultPoint::OrderUpdate));

    assert_eq!(controller.call_count(FaultPoint::OrderUpdate), 6);
}

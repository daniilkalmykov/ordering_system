pub mod common;
#[path = "common/use_case_failures.rs"]
mod support;

use common::FaultPoint;
use ordering_system::{
    GetProductError, GetProductUseCase, GetStockError, GetStockUseCase, ListProductsError,
    ListProductsUseCase, ReadDatabase, RepositoryError,
};
use support::{ExpectedCalls, InitialOrderState, OrderFixture, assert_calls, setup};

#[tokio::test]
async fn get_product_repository_failure() {
    let (mut db, controller) = setup();
    let fixture = OrderFixture::seed(&mut db, InitialOrderState::Pending).await;
    let product_id = *fixture.products[0].id();

    controller.reset();
    controller.fail_on(FaultPoint::ProductFindById, 1);

    let result = GetProductUseCase::new(db.product_reader())
        .execute(product_id)
        .await;

    assert_eq!(
        result,
        Err(GetProductError::Repository(RepositoryError::StorageFailure))
    );
    assert_calls(
        &controller,
        0,
        0,
        ExpectedCalls {
            product_find: 1,
            ..Default::default()
        },
    );
    fixture.assert_unchanged(&db).await;
}

#[tokio::test]
async fn list_products_repository_failure() {
    let (mut db, controller) = setup();
    let fixture = OrderFixture::seed(&mut db, InitialOrderState::Pending).await;

    controller.reset();
    controller.fail_on(FaultPoint::ProductFindAll, 1);

    let result = ListProductsUseCase::new(db.product_reader())
        .execute()
        .await;

    assert_eq!(
        result,
        Err(ListProductsError::Repository(
            RepositoryError::StorageFailure
        ))
    );
    assert_calls(
        &controller,
        0,
        0,
        ExpectedCalls {
            product_find_all: 1,
            ..Default::default()
        },
    );
    fixture.assert_unchanged(&db).await;
}

#[tokio::test]
async fn get_stock_repository_failure() {
    let (mut db, controller) = setup();
    let fixture = OrderFixture::seed(&mut db, InitialOrderState::Pending).await;
    let product_id = *fixture.products[0].id();

    controller.reset();
    controller.fail_on(FaultPoint::StockFindByProductId, 1);

    let result = GetStockUseCase::new(db.stock_reader())
        .execute(product_id)
        .await;

    assert_eq!(
        result,
        Err(GetStockError::Repository(RepositoryError::StorageFailure))
    );
    assert_calls(
        &controller,
        0,
        0,
        ExpectedCalls {
            stock_find: 1,
            ..Default::default()
        },
    );
    fixture.assert_unchanged(&db).await;
}

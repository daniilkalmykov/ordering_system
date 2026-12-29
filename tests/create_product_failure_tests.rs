pub mod common;
#[path = "common/use_case_failures.rs"]
mod support;

use common::FaultPoint;
use ordering_system::{
    CreateProductCommand, CreateProductError, CreateProductUseCase, Money, Product, ProductReader,
    ReadDatabase, RepositoryError, TransactionError,
};
use support::{ExpectedCalls, Failure, InitialOrderState, OrderFixture, assert_products, setup};

async fn assert_failure(failure: Failure, expected: ExpectedCalls) {
    let (mut db, controller) = setup();
    let fixture = OrderFixture::seed(&mut db, InitialOrderState::Pending).await;

    failure.inject(&controller);
    let result = CreateProductUseCase::new(&mut db)
        .execute(CreateProductCommand {
            name: "New product".to_owned(),
            price: Money::new(300),
        })
        .await;

    let expected_error = match failure {
        Failure::Repository(_, _) => {
            CreateProductError::Repository(RepositoryError::StorageFailure)
        }
        Failure::Begin => CreateProductError::Transaction(TransactionError::BeginFailed),
        Failure::Commit => CreateProductError::Transaction(TransactionError::CommitFailed),
        Failure::CommitUnknownBeforeApply | Failure::CommitUnknownAfterApply => {
            CreateProductError::Transaction(TransactionError::CommitOutcomeUnknown)
        }
    };
    assert_eq!(result, Err(expected_error));

    failure.assert_calls(&controller, expected);

    if failure.persists_changes() {
        // A generated ProductId is unavailable in Err. Identify the one new
        // record by comparing the catalog against the seeded product IDs.
        fixture.assert_order_and_stocks_unchanged(&db).await;
        let actual = db.product_reader().find_all().await.unwrap();
        let new_products: Vec<_> = actual
            .iter()
            .filter(|product| {
                !fixture
                    .products
                    .iter()
                    .any(|seeded| seeded.id() == product.id())
            })
            .collect();
        assert_eq!(new_products.len(), 1);

        let created = Product::new(*new_products[0].id(), "New product", Money::new(300));
        assert_eq!(
            db.product_reader().find_by_id(*created.id()).await,
            Ok(Some(created.clone()))
        );
        let mut expected = fixture.products.to_vec();
        expected.push(created);
        assert_products(&db, &expected).await;
    } else {
        // Before-apply failures must preserve the exact pre-existing catalog.
        fixture.assert_unchanged(&db).await;
    }
}

#[tokio::test]
async fn product_insert_failure() {
    assert_failure(
        Failure::Repository(FaultPoint::ProductInsert, 1),
        ExpectedCalls {
            product_insert: 1,
            ..Default::default()
        },
    )
    .await;
}

#[tokio::test]
async fn begin_failure() {
    assert_failure(Failure::Begin, ExpectedCalls::default()).await;
}

#[tokio::test]
async fn commit_failure() {
    assert_failure(
        Failure::Commit,
        ExpectedCalls {
            product_insert: 1,
            ..Default::default()
        },
    )
    .await;
}

#[tokio::test]
async fn commit_unknown_before_apply() {
    assert_failure(
        Failure::CommitUnknownBeforeApply,
        ExpectedCalls {
            product_insert: 1,
            ..Default::default()
        },
    )
    .await;
}

#[tokio::test]
async fn commit_unknown_after_apply() {
    assert_failure(
        Failure::CommitUnknownAfterApply,
        ExpectedCalls {
            product_insert: 1,
            ..Default::default()
        },
    )
    .await;
}

#[tokio::test]
async fn invalid_product_name_does_not_begin_transaction() {
    let (mut db, controller) = setup();

    let result = CreateProductUseCase::new(&mut db)
        .execute(CreateProductCommand {
            name: "Cof\0fee".to_owned(),
            price: Money::new(250),
        })
        .await;

    assert_eq!(result, Err(CreateProductError::InvalidProductName));
    support::assert_calls(&controller, 0, 0, ExpectedCalls::default());
}

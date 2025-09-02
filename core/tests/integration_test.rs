use core::*;
use core::domain::*;
use core::ledger::{InMemoryLedger, Ledger};
use core::posting::PostingEngine;
use core::posting_engine::CorePostingEngine;
use core::lifecycle::{AccountLifecycle, AccountLifecycleManager, OpenAccountRequest};
use core::events::{EventStore, EventPublisher};
use rust_decimal::Decimal;
use std::sync::Arc;
use uuid::Uuid;

struct MockEventPublisher;

#[async_trait::async_trait]
impl EventPublisher for MockEventPublisher {
    async fn publish(&self, _event: Event) -> core::error::Result<()> {
        Ok(())
    }
    
    async fn publish_batch(&self, _events: Vec<Event>) -> core::error::Result<()> {
        Ok(())
    }
}

#[tokio::test]
async fn test_account_creation_and_balance() {
    let ledger = Arc::new(InMemoryLedger::new());
    
    let account = Account {
        id: AccountId::new(),
        customer_id: CustomerId::new(),
        product_id: ProductId("savings".to_string()),
        status: AccountStatus::Active,
        opened_at: chrono::Utc::now(),
        closed_at: None,
        parameters: std::collections::HashMap::new(),
        metadata: std::collections::HashMap::new(),
    };
    
    let created_account = ledger.create_account(account.clone()).await.unwrap();
    assert_eq!(created_account.id, account.id);
    
    let balance = ledger.get_balance(&account.id).await.unwrap();
    assert_eq!(balance.current.amount, Decimal::ZERO);
    assert_eq!(balance.available.amount, Decimal::ZERO);
}

#[tokio::test]
async fn test_posting_engine() {
    let ledger = Arc::new(InMemoryLedger::new());
    let posting_engine = CorePostingEngine::new(ledger.clone());
    
    let account1 = Account {
        id: AccountId::new(),
        customer_id: CustomerId::new(),
        product_id: ProductId("checking".to_string()),
        status: AccountStatus::Active,
        opened_at: chrono::Utc::now(),
        closed_at: None,
        parameters: std::collections::HashMap::new(),
        metadata: std::collections::HashMap::new(),
    };
    
    let account2 = Account {
        id: AccountId::new(),
        customer_id: CustomerId::new(),
        product_id: ProductId("savings".to_string()),
        status: AccountStatus::Active,
        opened_at: chrono::Utc::now(),
        closed_at: None,
        parameters: std::collections::HashMap::new(),
        metadata: std::collections::HashMap::new(),
    };
    
    ledger.create_account(account1.clone()).await.unwrap();
    ledger.create_account(account2.clone()).await.unwrap();
    
    let funding_posting = PostingBatch {
        id: Uuid::new_v4(),
        instructions: vec![PostingInstruction {
            id: Uuid::new_v4(),
            instruction_type: PostingInstructionType::HardSettlement,
            from_account: AccountId(Uuid::nil()),
            to_account: account1.id.clone(),
            amount: Money::new(Decimal::from(1000), Currency::USD),
            value_date: chrono::Utc::now(),
            client_transaction_id: None,
            metadata: std::collections::HashMap::new(),
        }],
        client_batch_id: None,
        value_date: chrono::Utc::now(),
        created_at: chrono::Utc::now(),
    };
    
    ledger.post_transaction(funding_posting).await.unwrap();
    
    let transfer_posting = PostingBatch {
        id: Uuid::new_v4(),
        instructions: vec![PostingInstruction {
            id: Uuid::new_v4(),
            instruction_type: PostingInstructionType::HardSettlement,
            from_account: account1.id.clone(),
            to_account: account2.id.clone(),
            amount: Money::new(Decimal::from(250), Currency::USD),
            value_date: chrono::Utc::now(),
            client_transaction_id: Some("transfer_001".to_string()),
            metadata: std::collections::HashMap::new(),
        }],
        client_batch_id: Some("batch_001".to_string()),
        value_date: chrono::Utc::now(),
        created_at: chrono::Utc::now(),
    };
    
    let result = posting_engine.process_posting(transfer_posting).await.unwrap();
    assert_eq!(result.status, posting::PostingStatus::Accepted);
    assert_eq!(result.transactions.len(), 2);
    
    let balance1 = ledger.get_balance(&account1.id).await.unwrap();
    assert_eq!(balance1.current.amount, Decimal::from(750));
    
    let balance2 = ledger.get_balance(&account2.id).await.unwrap();
    assert_eq!(balance2.current.amount, Decimal::from(250));
}

#[tokio::test]
async fn test_insufficient_balance() {
    let ledger = Arc::new(InMemoryLedger::new());
    let posting_engine = CorePostingEngine::new(ledger.clone());
    
    let account1 = Account {
        id: AccountId::new(),
        customer_id: CustomerId::new(),
        product_id: ProductId("checking".to_string()),
        status: AccountStatus::Active,
        opened_at: chrono::Utc::now(),
        closed_at: None,
        parameters: std::collections::HashMap::new(),
        metadata: std::collections::HashMap::new(),
    };
    
    let account2 = Account {
        id: AccountId::new(),
        customer_id: CustomerId::new(),
        product_id: ProductId("savings".to_string()),
        status: AccountStatus::Active,
        opened_at: chrono::Utc::now(),
        closed_at: None,
        parameters: std::collections::HashMap::new(),
        metadata: std::collections::HashMap::new(),
    };
    
    ledger.create_account(account1.clone()).await.unwrap();
    ledger.create_account(account2.clone()).await.unwrap();
    
    let transfer_posting = PostingBatch {
        id: Uuid::new_v4(),
        instructions: vec![PostingInstruction {
            id: Uuid::new_v4(),
            instruction_type: PostingInstructionType::HardSettlement,
            from_account: account1.id.clone(),
            to_account: account2.id.clone(),
            amount: Money::new(Decimal::from(100), Currency::USD),
            value_date: chrono::Utc::now(),
            client_transaction_id: None,
            metadata: std::collections::HashMap::new(),
        }],
        client_batch_id: None,
        value_date: chrono::Utc::now(),
        created_at: chrono::Utc::now(),
    };
    
    let result = posting_engine.process_posting(transfer_posting).await;
    assert!(result.is_err());
    
    if let Err(error::CoreError::InsufficientBalance { required, available }) = result {
        assert_eq!(required, Decimal::from(100));
        assert_eq!(available, Decimal::ZERO);
    } else {
        panic!("Expected InsufficientBalance error");
    }
}

#[tokio::test]
async fn test_account_lifecycle() {
    let ledger = Arc::new(InMemoryLedger::new());
    let event_publisher = Arc::new(MockEventPublisher);
    let event_store = Arc::new(EventStore::new(event_publisher));
    let lifecycle_manager = AccountLifecycleManager::new(ledger.clone(), event_store);
    
    let request = OpenAccountRequest {
        customer_id: CustomerId::new(),
        product_id: ProductId("business_checking".to_string()),
        initial_deposit: Some(Money::new(Decimal::from(5000), Currency::USD)),
        parameters: std::collections::HashMap::new(),
        metadata: std::collections::HashMap::new(),
    };
    
    let account = lifecycle_manager.open_account(request).await.unwrap();
    assert_eq!(account.status, AccountStatus::Pending);
    
    lifecycle_manager.activate_account(&account.id).await.unwrap();
    
    let updated_account = ledger.get_account(&account.id).await.unwrap();
    assert_eq!(updated_account.status, AccountStatus::Active);
    
    lifecycle_manager.suspend_account(&account.id, "Suspicious activity".to_string()).await.unwrap();
    
    let suspended_account = ledger.get_account(&account.id).await.unwrap();
    assert_eq!(suspended_account.status, AccountStatus::Suspended);
    
    lifecycle_manager.reactivate_account(&account.id).await.unwrap();
    
    let reactivated_account = ledger.get_account(&account.id).await.unwrap();
    assert_eq!(reactivated_account.status, AccountStatus::Active);
}

#[tokio::test]
async fn test_holds() {
    let ledger = Arc::new(InMemoryLedger::new());
    
    let account = Account {
        id: AccountId::new(),
        customer_id: CustomerId::new(),
        product_id: ProductId("checking".to_string()),
        status: AccountStatus::Active,
        opened_at: chrono::Utc::now(),
        closed_at: None,
        parameters: std::collections::HashMap::new(),
        metadata: std::collections::HashMap::new(),
    };
    
    ledger.create_account(account.clone()).await.unwrap();
    
    let funding_posting = PostingBatch {
        id: Uuid::new_v4(),
        instructions: vec![PostingInstruction {
            id: Uuid::new_v4(),
            instruction_type: PostingInstructionType::HardSettlement,
            from_account: AccountId(Uuid::nil()),
            to_account: account.id.clone(),
            amount: Money::new(Decimal::from(1000), Currency::USD),
            value_date: chrono::Utc::now(),
            client_transaction_id: None,
            metadata: std::collections::HashMap::new(),
        }],
        client_batch_id: None,
        value_date: chrono::Utc::now(),
        created_at: chrono::Utc::now(),
    };
    
    ledger.post_transaction(funding_posting).await.unwrap();
    
    let hold = Hold {
        id: Uuid::new_v4(),
        amount: Money::new(Decimal::from(200), Currency::USD),
        reason: "Pending authorization".to_string(),
        expires_at: Some(chrono::Utc::now() + chrono::Duration::hours(24)),
        created_at: chrono::Utc::now(),
    };
    
    ledger.hold_funds(&account.id, hold.clone()).await.unwrap();
    
    let balance = ledger.get_balance(&account.id).await.unwrap();
    assert_eq!(balance.current.amount, Decimal::from(1000));
    assert_eq!(balance.available.amount, Decimal::from(800));
    assert_eq!(balance.holds.len(), 1);
    
    ledger.release_hold(&account.id, hold.id).await.unwrap();
    
    let balance_after = ledger.get_balance(&account.id).await.unwrap();
    assert_eq!(balance_after.available.amount, Decimal::from(1000));
    assert_eq!(balance_after.holds.len(), 0);
}
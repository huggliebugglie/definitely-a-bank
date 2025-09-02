use crate::domain::*;
use crate::error::Result;
use crate::events::{EventPublisher, EventStore};
use crate::ledger::Ledger;
use async_trait::async_trait;
use chrono::Utc;
use std::sync::Arc;
use uuid::Uuid;

#[async_trait]
pub trait AccountLifecycle: Send + Sync {
    async fn open_account(&self, request: OpenAccountRequest) -> Result<Account>;
    async fn activate_account(&self, account_id: &AccountId) -> Result<()>;
    async fn suspend_account(&self, account_id: &AccountId, reason: String) -> Result<()>;
    async fn reactivate_account(&self, account_id: &AccountId) -> Result<()>;
    async fn close_account(&self, account_id: &AccountId, reason: String) -> Result<()>;
}

pub struct OpenAccountRequest {
    pub customer_id: CustomerId,
    pub product_id: ProductId,
    pub initial_deposit: Option<Money>,
    pub parameters: std::collections::HashMap<String, serde_json::Value>,
    pub metadata: std::collections::HashMap<String, String>,
}

pub struct AccountLifecycleManager<L: Ledger> {
    ledger: Arc<L>,
    event_store: Arc<EventStore>,
    contract_executor: Option<Arc<contracts::hooks::HookExecutor>>,
}

impl<L: Ledger> AccountLifecycleManager<L> {
    pub fn new(ledger: Arc<L>, event_store: Arc<EventStore>) -> Self {
        Self {
            ledger,
            event_store,
            contract_executor: None,
        }
    }
    
    pub fn with_contract_executor(mut self, executor: Arc<contracts::hooks::HookExecutor>) -> Self {
        self.contract_executor = Some(executor);
        self
    }
    
    async fn execute_activation_hooks(&self, account: &Account) -> Result<Vec<contracts::interface::Directive>> {
        if let Some(executor) = &self.contract_executor {
            let context = contracts::interface::SmartContractContext {
                account: account.clone(),
                effective_date: Utc::now(),
                parameters: account.parameters.clone(),
            };
            
            let hook_request = contracts::interface::HookRequest {
                hook_type: contracts::interface::HookType::AccountActivation,
                context,
                payload: serde_json::Value::Null,
            };
            
            let response = executor.execute_hook(hook_request).await?;
            
            if !response.accepted {
                return Err(crate::error::CoreError::SmartContractError(
                    response.rejection_reason.unwrap_or_else(|| "Account activation rejected".to_string())
                ));
            }
            
            Ok(response.directives)
        } else {
            Ok(Vec::new())
        }
    }
    
    async fn execute_closure_hooks(&self, account: &Account) -> Result<Vec<contracts::interface::Directive>> {
        if let Some(executor) = &self.contract_executor {
            let context = contracts::interface::SmartContractContext {
                account: account.clone(),
                effective_date: Utc::now(),
                parameters: account.parameters.clone(),
            };
            
            let hook_request = contracts::interface::HookRequest {
                hook_type: contracts::interface::HookType::AccountClosure,
                context,
                payload: serde_json::Value::Null,
            };
            
            let response = executor.execute_hook(hook_request).await?;
            Ok(response.directives)
        } else {
            Ok(Vec::new())
        }
    }
    
    async fn process_directives(&self, directives: Vec<contracts::interface::Directive>) -> Result<()> {
        for directive in directives {
            match directive {
                contracts::interface::Directive::PostTransaction(instruction) => {
                    tracing::info!("Processing transaction directive: {:?}", instruction);
                }
                contracts::interface::Directive::ScheduleEvent(event) => {
                    tracing::info!("Scheduling event: {:?}", event);
                }
                contracts::interface::Directive::SendNotification(notification) => {
                    tracing::info!("Sending notification: {:?}", notification);
                }
                contracts::interface::Directive::UpdateParameter(name, value) => {
                    tracing::info!("Updating parameter {} = {:?}", name, value);
                }
                contracts::interface::Directive::UpdateMetadata(metadata) => {
                    tracing::info!("Updating metadata: {:?}", metadata);
                }
            }
        }
        Ok(())
    }
}

#[async_trait]
impl<L: Ledger> AccountLifecycle for AccountLifecycleManager<L> {
    async fn open_account(&self, request: OpenAccountRequest) -> Result<Account> {
        let account = Account {
            id: AccountId::new(),
            customer_id: request.customer_id,
            product_id: request.product_id,
            status: AccountStatus::Pending,
            opened_at: Utc::now(),
            closed_at: None,
            parameters: request.parameters,
            metadata: request.metadata,
        };
        
        let created = self.ledger.create_account(account).await?;
        
        let event = EventStore::create_event(
            EventType::AccountOpened,
            format!("{:?}", created.id),
            serde_json::to_value(&created)?,
        );
        self.event_store.append(event).await?;
        
        if let Some(initial_deposit) = request.initial_deposit {
            let posting = PostingBatch {
                id: Uuid::new_v4(),
                instructions: vec![PostingInstruction {
                    id: Uuid::new_v4(),
                    instruction_type: PostingInstructionType::HardSettlement,
                    from_account: AccountId(Uuid::nil()),
                    to_account: created.id.clone(),
                    amount: initial_deposit,
                    value_date: Utc::now(),
                    client_transaction_id: Some("initial_deposit".to_string()),
                    metadata: std::collections::HashMap::new(),
                }],
                client_batch_id: Some("account_opening".to_string()),
                value_date: Utc::now(),
                created_at: Utc::now(),
            };
            
            self.ledger.post_transaction(posting).await?;
        }
        
        Ok(created)
    }
    
    async fn activate_account(&self, account_id: &AccountId) -> Result<()> {
        let account = self.ledger.get_account(account_id).await?;
        
        if !matches!(account.status, AccountStatus::Pending) {
            return Err(crate::error::CoreError::ValidationError(
                "Account must be in pending status to activate".to_string()
            ));
        }
        
        self.ledger.update_account_status(account_id, AccountStatus::Active).await?;
        
        let directives = self.execute_activation_hooks(&account).await?;
        self.process_directives(directives).await?;
        
        let event = EventStore::create_event(
            EventType::ProductParameterChanged,
            format!("{:?}", account_id),
            serde_json::json!({
                "status_change": {
                    "from": "Pending",
                    "to": "Active"
                }
            }),
        );
        self.event_store.append(event).await?;
        
        Ok(())
    }
    
    async fn suspend_account(&self, account_id: &AccountId, reason: String) -> Result<()> {
        let account = self.ledger.get_account(account_id).await?;
        
        if !matches!(account.status, AccountStatus::Active) {
            return Err(crate::error::CoreError::ValidationError(
                "Only active accounts can be suspended".to_string()
            ));
        }
        
        self.ledger.update_account_status(account_id, AccountStatus::Suspended).await?;
        
        let event = EventStore::create_event(
            EventType::ProductParameterChanged,
            format!("{:?}", account_id),
            serde_json::json!({
                "status_change": {
                    "from": "Active",
                    "to": "Suspended",
                    "reason": reason
                }
            }),
        );
        self.event_store.append(event).await?;
        
        Ok(())
    }
    
    async fn reactivate_account(&self, account_id: &AccountId) -> Result<()> {
        let account = self.ledger.get_account(account_id).await?;
        
        if !matches!(account.status, AccountStatus::Suspended) {
            return Err(crate::error::CoreError::ValidationError(
                "Only suspended accounts can be reactivated".to_string()
            ));
        }
        
        self.ledger.update_account_status(account_id, AccountStatus::Active).await?;
        
        let event = EventStore::create_event(
            EventType::ProductParameterChanged,
            format!("{:?}", account_id),
            serde_json::json!({
                "status_change": {
                    "from": "Suspended",
                    "to": "Active"
                }
            }),
        );
        self.event_store.append(event).await?;
        
        Ok(())
    }
    
    async fn close_account(&self, account_id: &AccountId, reason: String) -> Result<()> {
        let mut account = self.ledger.get_account(account_id).await?;
        
        let balance = self.ledger.get_balance(account_id).await?;
        if balance.current.amount != rust_decimal::Decimal::ZERO {
            return Err(crate::error::CoreError::ValidationError(
                format!("Account has non-zero balance: {}", balance.current.amount)
            ));
        }
        
        let directives = self.execute_closure_hooks(&account).await?;
        self.process_directives(directives).await?;
        
        account.closed_at = Some(Utc::now());
        self.ledger.update_account_status(account_id, AccountStatus::Closed).await?;
        
        let event = EventStore::create_event(
            EventType::AccountClosed,
            format!("{:?}", account_id),
            serde_json::json!({
                "closed_at": account.closed_at,
                "reason": reason
            }),
        );
        self.event_store.append(event).await?;
        
        Ok(())
    }
}

use contracts;
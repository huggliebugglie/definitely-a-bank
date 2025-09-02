use crate::domain::*;
use crate::error::{CoreError, Result};
use crate::ledger::Ledger;
use crate::posting::*;
use async_trait::async_trait;
use chrono::Utc;
use std::sync::Arc;
use uuid::Uuid;

pub struct CorePostingEngine<L: Ledger> {
    ledger: Arc<L>,
    validator: PostingValidator,
    contract_executor: Option<Arc<contracts::hooks::HookExecutor>>,
}

impl<L: Ledger> CorePostingEngine<L> {
    pub fn new(ledger: Arc<L>) -> Self {
        Self {
            ledger,
            validator: PostingValidator::new(),
            contract_executor: None,
        }
    }
    
    pub fn with_contract_executor(mut self, executor: Arc<contracts::hooks::HookExecutor>) -> Self {
        self.contract_executor = Some(executor);
        self
    }
    
    async fn execute_pre_posting_hooks(
        &self,
        posting: &PostingBatch,
    ) -> Result<Vec<contracts::interface::Directive>> {
        if let Some(executor) = &self.contract_executor {
            let mut all_directives = Vec::new();
            
            for instruction in &posting.instructions {
                let account = self.ledger.get_account(&instruction.from_account).await?;
                
                let context = contracts::interface::SmartContractContext {
                    account: account.clone(),
                    effective_date: Utc::now(),
                    parameters: account.parameters.clone(),
                };
                
                let hook_request = contracts::interface::HookRequest {
                    hook_type: contracts::interface::HookType::PrePosting,
                    context,
                    payload: serde_json::to_value(instruction)?,
                };
                
                let response = executor.execute_hook(hook_request).await?;
                
                if !response.accepted {
                    return Err(CoreError::SmartContractError(
                        response.rejection_reason.unwrap_or_else(|| "Rejected by smart contract".to_string())
                    ));
                }
                
                all_directives.extend(response.directives);
            }
            
            Ok(all_directives)
        } else {
            Ok(Vec::new())
        }
    }
    
    async fn execute_post_posting_hooks(
        &self,
        transactions: &[Transaction],
    ) -> Result<Vec<contracts::interface::Directive>> {
        if let Some(executor) = &self.contract_executor {
            let mut all_directives = Vec::new();
            
            for transaction in transactions {
                let account = self.ledger.get_account(&transaction.account_id).await?;
                
                let context = contracts::interface::SmartContractContext {
                    account: account.clone(),
                    effective_date: Utc::now(),
                    parameters: account.parameters.clone(),
                };
                
                let hook_request = contracts::interface::HookRequest {
                    hook_type: contracts::interface::HookType::PostPosting,
                    context,
                    payload: serde_json::to_value(transaction)?,
                };
                
                let response = executor.execute_hook(hook_request).await?;
                all_directives.extend(response.directives);
            }
            
            Ok(all_directives)
        } else {
            Ok(Vec::new())
        }
    }
    
    async fn process_directives(&self, directives: Vec<contracts::interface::Directive>) -> Result<()> {
        for directive in directives {
            match directive {
                contracts::interface::Directive::PostTransaction(instruction) => {
                    let batch = PostingBatch {
                        id: Uuid::new_v4(),
                        instructions: vec![instruction],
                        client_batch_id: None,
                        value_date: Utc::now(),
                        created_at: Utc::now(),
                    };
                    
                    self.ledger.post_transaction(batch).await?;
                }
                contracts::interface::Directive::UpdateParameter(name, value) => {
                    tracing::info!("Parameter update requested: {} = {:?}", name, value);
                }
                contracts::interface::Directive::ScheduleEvent(event) => {
                    tracing::info!("Event scheduled: {:?}", event);
                }
                contracts::interface::Directive::SendNotification(notification) => {
                    tracing::info!("Notification queued: {:?}", notification);
                }
                contracts::interface::Directive::UpdateMetadata(metadata) => {
                    tracing::info!("Metadata update: {:?}", metadata);
                }
            }
        }
        
        Ok(())
    }
}

#[async_trait]
impl<L: Ledger> PostingEngine for CorePostingEngine<L> {
    async fn validate_posting(&self, posting: &PostingBatch) -> Result<()> {
        self.validator.validate_batch(posting).await?;
        
        for instruction in &posting.instructions {
            let from_account = self.ledger.get_account(&instruction.from_account).await?;
            let to_account = self.ledger.get_account(&instruction.to_account).await?;
            
            if !matches!(from_account.status, AccountStatus::Active) {
                return Err(CoreError::ValidationError(
                    format!("Source account {:?} is not active", instruction.from_account)
                ));
            }
            
            if !matches!(to_account.status, AccountStatus::Active) {
                return Err(CoreError::ValidationError(
                    format!("Destination account {:?} is not active", instruction.to_account)
                ));
            }
            
            let balance = self.ledger.get_balance(&instruction.from_account).await?;
            if balance.available.amount < instruction.amount.amount {
                return Err(CoreError::InsufficientBalance {
                    required: instruction.amount.amount,
                    available: balance.available.amount,
                });
            }
        }
        
        Ok(())
    }
    
    async fn process_posting(&self, posting: PostingBatch) -> Result<PostingResult> {
        self.validate_posting(&posting).await?;
        
        let pre_directives = self.execute_pre_posting_hooks(&posting).await?;
        
        let transactions = self.ledger.post_transaction(posting.clone()).await?;
        
        let post_directives = self.execute_post_posting_hooks(&transactions).await?;
        
        self.process_directives(pre_directives).await?;
        self.process_directives(post_directives).await?;
        
        Ok(PostingResult {
            posting_id: posting.id,
            status: PostingStatus::Accepted,
            transactions,
            errors: Vec::new(),
            processed_at: Utc::now(),
        })
    }
    
    async fn reverse_posting(&self, original_posting_id: Uuid) -> Result<PostingResult> {
        Err(CoreError::InternalError("Reversal not yet implemented".to_string()))
    }
}

use contracts;
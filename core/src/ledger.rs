use crate::domain::*;
use crate::error::Result;
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use std::collections::HashMap;

#[async_trait]
pub trait Ledger: Send + Sync {
    async fn create_account(&self, account: Account) -> Result<Account>;
    async fn get_account(&self, id: &AccountId) -> Result<Account>;
    async fn update_account_status(&self, id: &AccountId, status: AccountStatus) -> Result<()>;
    
    async fn get_balance(&self, account_id: &AccountId) -> Result<Balance>;
    async fn get_transactions(
        &self, 
        account_id: &AccountId,
        from: Option<DateTime<Utc>>,
        to: Option<DateTime<Utc>>,
        limit: Option<usize>,
    ) -> Result<Vec<Transaction>>;
    
    async fn post_transaction(&self, posting: PostingBatch) -> Result<Vec<Transaction>>;
    async fn hold_funds(&self, account_id: &AccountId, hold: Hold) -> Result<()>;
    async fn release_hold(&self, account_id: &AccountId, hold_id: Uuid) -> Result<()>;
}

pub struct InMemoryLedger {
    accounts: tokio::sync::RwLock<HashMap<AccountId, Account>>,
    balances: tokio::sync::RwLock<HashMap<AccountId, Balance>>,
    transactions: tokio::sync::RwLock<Vec<Transaction>>,
    holds: tokio::sync::RwLock<HashMap<AccountId, Vec<Hold>>>,
}

impl InMemoryLedger {
    pub fn new() -> Self {
        Self {
            accounts: tokio::sync::RwLock::new(HashMap::new()),
            balances: tokio::sync::RwLock::new(HashMap::new()),
            transactions: tokio::sync::RwLock::new(Vec::new()),
            holds: tokio::sync::RwLock::new(HashMap::new()),
        }
    }
}

#[async_trait]
impl Ledger for InMemoryLedger {
    async fn create_account(&self, account: Account) -> Result<Account> {
        let mut accounts = self.accounts.write().await;
        let mut balances = self.balances.write().await;
        
        let balance = Balance {
            account_id: account.id.clone(),
            available: Money::zero(Currency::USD),
            current: Money::zero(Currency::USD),
            pending: Money::zero(Currency::USD),
            holds: Vec::new(),
            as_of: Utc::now(),
        };
        
        balances.insert(account.id.clone(), balance);
        accounts.insert(account.id.clone(), account.clone());
        
        Ok(account)
    }
    
    async fn get_account(&self, id: &AccountId) -> Result<Account> {
        let accounts = self.accounts.read().await;
        accounts.get(id)
            .cloned()
            .ok_or_else(|| crate::error::CoreError::AccountNotFound(format!("{:?}", id)))
    }
    
    async fn update_account_status(&self, id: &AccountId, status: AccountStatus) -> Result<()> {
        let mut accounts = self.accounts.write().await;
        if let Some(account) = accounts.get_mut(id) {
            account.status = status;
            Ok(())
        } else {
            Err(crate::error::CoreError::AccountNotFound(format!("{:?}", id)))
        }
    }
    
    async fn get_balance(&self, account_id: &AccountId) -> Result<Balance> {
        let balances = self.balances.read().await;
        balances.get(account_id)
            .cloned()
            .ok_or_else(|| crate::error::CoreError::AccountNotFound(format!("{:?}", account_id)))
    }
    
    async fn get_transactions(
        &self,
        account_id: &AccountId,
        from: Option<DateTime<Utc>>,
        to: Option<DateTime<Utc>>,
        limit: Option<usize>,
    ) -> Result<Vec<Transaction>> {
        let transactions = self.transactions.read().await;
        let mut filtered: Vec<Transaction> = transactions
            .iter()
            .filter(|t| &t.account_id == account_id)
            .filter(|t| from.map_or(true, |f| t.created_at >= f))
            .filter(|t| to.map_or(true, |to| t.created_at <= to))
            .cloned()
            .collect();
        
        filtered.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        
        if let Some(limit) = limit {
            filtered.truncate(limit);
        }
        
        Ok(filtered)
    }
    
    async fn post_transaction(&self, posting: PostingBatch) -> Result<Vec<Transaction>> {
        let mut transactions = self.transactions.write().await;
        let mut balances = self.balances.write().await;
        let mut result = Vec::new();
        
        for instruction in posting.instructions {
            let from_balance = balances.get_mut(&instruction.from_account)
                .ok_or_else(|| crate::error::CoreError::AccountNotFound(
                    format!("{:?}", instruction.from_account)
                ))?;
            
            if from_balance.available.amount < instruction.amount.amount {
                return Err(crate::error::CoreError::InsufficientBalance {
                    required: instruction.amount.amount,
                    available: from_balance.available.amount,
                });
            }
            
            from_balance.available.amount -= instruction.amount.amount;
            from_balance.current.amount -= instruction.amount.amount;
            
            let debit_tx = Transaction {
                id: TransactionId::new(),
                account_id: instruction.from_account.clone(),
                transaction_type: TransactionType::Debit,
                amount: instruction.amount.clone(),
                balance_after: from_balance.current.clone(),
                description: format!("Transfer to {:?}", instruction.to_account),
                reference: instruction.client_transaction_id.clone(),
                created_at: Utc::now(),
                value_date: instruction.value_date,
                metadata: instruction.metadata.clone(),
            };
            
            transactions.push(debit_tx.clone());
            result.push(debit_tx);
            
            let to_balance = balances.get_mut(&instruction.to_account)
                .ok_or_else(|| crate::error::CoreError::AccountNotFound(
                    format!("{:?}", instruction.to_account)
                ))?;
            
            to_balance.available.amount += instruction.amount.amount;
            to_balance.current.amount += instruction.amount.amount;
            
            let credit_tx = Transaction {
                id: TransactionId::new(),
                account_id: instruction.to_account.clone(),
                transaction_type: TransactionType::Credit,
                amount: instruction.amount.clone(),
                balance_after: to_balance.current.clone(),
                description: format!("Transfer from {:?}", instruction.from_account),
                reference: instruction.client_transaction_id,
                created_at: Utc::now(),
                value_date: instruction.value_date,
                metadata: instruction.metadata,
            };
            
            transactions.push(credit_tx.clone());
            result.push(credit_tx);
        }
        
        Ok(result)
    }
    
    async fn hold_funds(&self, account_id: &AccountId, hold: Hold) -> Result<()> {
        let mut balances = self.balances.write().await;
        let mut holds = self.holds.write().await;
        
        let balance = balances.get_mut(account_id)
            .ok_or_else(|| crate::error::CoreError::AccountNotFound(format!("{:?}", account_id)))?;
        
        if balance.available.amount < hold.amount.amount {
            return Err(crate::error::CoreError::InsufficientBalance {
                required: hold.amount.amount,
                available: balance.available.amount,
            });
        }
        
        balance.available.amount -= hold.amount.amount;
        balance.holds.push(hold.clone());
        
        holds.entry(account_id.clone())
            .or_insert_with(Vec::new)
            .push(hold);
        
        Ok(())
    }
    
    async fn release_hold(&self, account_id: &AccountId, hold_id: Uuid) -> Result<()> {
        let mut balances = self.balances.write().await;
        let mut holds = self.holds.write().await;
        
        let balance = balances.get_mut(account_id)
            .ok_or_else(|| crate::error::CoreError::AccountNotFound(format!("{:?}", account_id)))?;
        
        if let Some(pos) = balance.holds.iter().position(|h| h.id == hold_id) {
            let hold = balance.holds.remove(pos);
            balance.available.amount += hold.amount.amount;
        }
        
        if let Some(account_holds) = holds.get_mut(account_id) {
            account_holds.retain(|h| h.id != hold_id);
        }
        
        Ok(())
    }
}
use crate::domain::*;
use crate::error::Result;
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use std::collections::HashMap;

#[async_trait]
pub trait PostingEngine: Send + Sync {
    async fn validate_posting(&self, posting: &PostingBatch) -> Result<()>;
    async fn process_posting(&self, posting: PostingBatch) -> Result<PostingResult>;
    async fn reverse_posting(&self, original_posting_id: Uuid) -> Result<PostingResult>;
}

#[derive(Debug, Clone)]
pub struct PostingResult {
    pub posting_id: Uuid,
    pub status: PostingStatus,
    pub transactions: Vec<Transaction>,
    pub errors: Vec<PostingError>,
    pub processed_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub enum PostingStatus {
    Accepted,
    Rejected,
    PartiallyAccepted,
}

#[derive(Debug, Clone)]
pub struct PostingError {
    pub instruction_index: usize,
    pub error_type: PostingErrorType,
    pub message: String,
}

#[derive(Debug, Clone)]
pub enum PostingErrorType {
    InsufficientFunds,
    AccountNotFound,
    InvalidAmount,
    LimitExceeded,
    ValidationFailed,
    SmartContractRejection,
}

pub struct PostingValidator {
    limits: HashMap<String, Decimal>,
}

impl PostingValidator {
    pub fn new() -> Self {
        Self {
            limits: HashMap::new(),
        }
    }
    
    pub async fn validate_instruction(&self, instruction: &PostingInstruction) -> Result<()> {
        if instruction.amount.amount <= Decimal::ZERO {
            return Err(crate::error::CoreError::ValidationError(
                "Amount must be positive".to_string()
            ));
        }
        
        if instruction.from_account == instruction.to_account {
            return Err(crate::error::CoreError::ValidationError(
                "Cannot transfer to same account".to_string()
            ));
        }
        
        Ok(())
    }
    
    pub async fn validate_batch(&self, batch: &PostingBatch) -> Result<()> {
        if batch.instructions.is_empty() {
            return Err(crate::error::CoreError::ValidationError(
                "Posting batch cannot be empty".to_string()
            ));
        }
        
        for instruction in &batch.instructions {
            self.validate_instruction(instruction).await?;
        }
        
        Ok(())
    }
}

use rust_decimal::Decimal;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum CoreError {
    #[error("Account not found: {0}")]
    AccountNotFound(String),
    
    #[error("Product not found: {0}")]
    ProductNotFound(String),
    
    #[error("Insufficient balance: required {required}, available {available}")]
    InsufficientBalance {
        required: rust_decimal::Decimal,
        available: rust_decimal::Decimal,
    },
    
    #[error("Invalid transaction: {0}")]
    InvalidTransaction(String),
    
    #[error("Smart contract execution failed: {0}")]
    SmartContractError(String),
    
    #[error("Validation failed: {0}")]
    ValidationError(String),
    
    #[error("Database error: {0}")]
    DatabaseError(#[from] sqlx::Error),
    
    #[error("Serialization error: {0}")]
    SerializationError(#[from] serde_json::Error),
    
    #[error("Internal error: {0}")]
    InternalError(String),
}

pub type Result<T> = std::result::Result<T, CoreError>;
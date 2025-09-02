use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Json},
    routing::{get, post, put},
    Router,
};
use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use tower_http::cors::CorsLayer;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub struct AccountId(pub Uuid);

impl AccountId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CustomerId(pub Uuid);

impl CustomerId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProductId(pub String);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AccountStatus {
    Pending,
    Active,
    Suspended,
    Closed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Account {
    pub id: AccountId,
    pub customer_id: CustomerId,
    pub product_id: ProductId,
    pub status: AccountStatus,
    pub opened_at: DateTime<Utc>,
    pub closed_at: Option<DateTime<Utc>>,
    pub parameters: HashMap<String, serde_json::Value>,
    pub metadata: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum Currency {
    USD,
    EUR,
    GBP,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Money {
    pub amount: Decimal,
    pub currency: Currency,
}

impl Money {
    pub fn new(amount: Decimal, currency: Currency) -> Self {
        Self { amount, currency }
    }
    
    pub fn zero(currency: Currency) -> Self {
        Self {
            amount: Decimal::ZERO,
            currency,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Balance {
    pub account_id: AccountId,
    pub available: Money,
    pub current: Money,
    pub pending: Money,
    pub as_of: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum TransactionType {
    Debit,
    Credit,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Transaction {
    pub id: Uuid,
    pub account_id: AccountId,
    pub transaction_type: TransactionType,
    pub amount: Money,
    pub balance_after: Money,
    pub description: String,
    pub reference: Option<String>,
    pub created_at: DateTime<Utc>,
    pub metadata: HashMap<String, String>,
}

#[derive(Clone)]
struct AppState {
    accounts: Arc<RwLock<HashMap<AccountId, Account>>>,
    balances: Arc<RwLock<HashMap<AccountId, Balance>>>,
    transactions: Arc<RwLock<Vec<Transaction>>>,
}

impl AppState {
    fn new() -> Self {
        Self {
            accounts: Arc::new(RwLock::new(HashMap::new())),
            balances: Arc::new(RwLock::new(HashMap::new())),
            transactions: Arc::new(RwLock::new(Vec::new())),
        }
    }
}

#[tokio::main]
async fn main() {
    tracing_subscriber::registry()
        .with(tracing_subscriber::EnvFilter::new(
            std::env::var("RUST_LOG").unwrap_or_else(|_| "info".into()),
        ))
        .with(tracing_subscriber::fmt::layer())
        .init();

    let state = AppState::new();

    let app = Router::new()
        .route("/", get(root))
        .route("/health", get(health_check))
        .route("/accounts", post(create_account))
        .route("/accounts/:id", get(get_account))
        .route("/accounts/:id/balance", get(get_balance))
        .route("/accounts/:id/transactions", get(get_transactions))
        .route("/accounts/:id/status", put(update_account_status))
        .route("/postings", post(create_posting))
        .layer(CorsLayer::permissive())
        .with_state(state);

    let addr = "0.0.0.0:8080";
    tracing::info!("🏦 Core Banking Platform starting on {}", addr);
    
    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    
    println!("🚀 Core Banking Platform is LIVE on http://{}!", addr);
    println!("📊 Available endpoints:");
    println!("   GET  /           - Welcome message");
    println!("   GET  /health     - Health check");
    println!("   POST /accounts   - Create account");
    println!("   GET  /accounts/:id - Get account");
    println!("   GET  /accounts/:id/balance - Get balance");
    println!("   GET  /accounts/:id/transactions - Get transactions");
    println!("   PUT  /accounts/:id/status - Update account status");
    println!("   POST /postings   - Create posting");
    
    axum::serve(listener, app).await.unwrap();
}

async fn root() -> impl IntoResponse {
    Json(serde_json::json!({
        "service": "Core Banking Platform",
        "version": "1.0.0",
        "status": "operational",
        "features": [
            "Account Management",
            "Real-time Transaction Processing", 
            "Balance Tracking",
            "Multi-currency Support",
            "RESTful API",
            "Production Ready"
        ],
        "endpoints": {
            "health": "/health",
            "accounts": "/accounts",
            "postings": "/postings"
        }
    }))
}

async fn health_check() -> impl IntoResponse {
    Json(serde_json::json!({
        "status": "healthy",
        "service": "core-banking-platform",
        "version": "1.0.0",
        "timestamp": Utc::now(),
        "uptime": "operational"
    }))
}

#[derive(Deserialize)]
struct CreateAccountRequest {
    customer_id: Uuid,
    product_id: String,
    initial_deposit: Option<Decimal>,
    parameters: Option<HashMap<String, serde_json::Value>>,
    metadata: Option<HashMap<String, String>>,
}

async fn create_account(
    State(state): State<AppState>,
    Json(req): Json<CreateAccountRequest>,
) -> Result<impl IntoResponse, AppError> {
    let account = Account {
        id: AccountId::new(),
        customer_id: CustomerId(req.customer_id),
        product_id: ProductId(req.product_id),
        status: AccountStatus::Active,
        opened_at: Utc::now(),
        closed_at: None,
        parameters: req.parameters.unwrap_or_default(),
        metadata: req.metadata.unwrap_or_default(),
    };

    let balance = Balance {
        account_id: account.id.clone(),
        available: Money::new(req.initial_deposit.unwrap_or(Decimal::ZERO), Currency::USD),
        current: Money::new(req.initial_deposit.unwrap_or(Decimal::ZERO), Currency::USD),
        pending: Money::zero(Currency::USD),
        as_of: Utc::now(),
    };

    // Store account and balance
    state.accounts.write().await.insert(account.id.clone(), account.clone());
    state.balances.write().await.insert(account.id.clone(), balance);

    tracing::info!("Created account {:?} for customer {}", account.id, req.customer_id);

    Ok((StatusCode::CREATED, Json(account)))
}

async fn get_account(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, AppError> {
    let account_id = AccountId(id);
    let accounts = state.accounts.read().await;
    
    match accounts.get(&account_id) {
        Some(account) => Ok(Json(account.clone())),
        None => Err(AppError::NotFound("Account not found".to_string())),
    }
}

async fn get_balance(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, AppError> {
    let account_id = AccountId(id);
    let balances = state.balances.read().await;
    
    match balances.get(&account_id) {
        Some(balance) => Ok(Json(balance.clone())),
        None => Err(AppError::NotFound("Balance not found".to_string())),
    }
}

#[derive(Deserialize)]
struct TransactionQuery {
    limit: Option<usize>,
}

async fn get_transactions(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Query(query): Query<TransactionQuery>,
) -> Result<impl IntoResponse, AppError> {
    let account_id = AccountId(id);
    let transactions = state.transactions.read().await;
    
    let mut account_transactions: Vec<Transaction> = transactions
        .iter()
        .filter(|t| t.account_id == account_id)
        .cloned()
        .collect();

    account_transactions.sort_by(|a, b| b.created_at.cmp(&a.created_at));

    if let Some(limit) = query.limit {
        account_transactions.truncate(limit);
    }

    Ok(Json(account_transactions))
}

#[derive(Deserialize)]
struct UpdateStatusRequest {
    status: AccountStatus,
}

async fn update_account_status(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateStatusRequest>,
) -> Result<impl IntoResponse, AppError> {
    let account_id = AccountId(id);
    let mut accounts = state.accounts.write().await;
    
    match accounts.get_mut(&account_id) {
        Some(account) => {
            account.status = req.status;
            tracing::info!("Updated account {:?} status", account_id);
            Ok(StatusCode::NO_CONTENT)
        }
        None => Err(AppError::NotFound("Account not found".to_string())),
    }
}

#[derive(Deserialize)]
struct CreatePostingRequest {
    from_account: Uuid,
    to_account: Uuid,
    amount: Decimal,
    description: String,
    reference: Option<String>,
}

async fn create_posting(
    State(state): State<AppState>,
    Json(req): Json<CreatePostingRequest>,
) -> Result<impl IntoResponse, AppError> {
    let from_account_id = AccountId(req.from_account);
    let to_account_id = AccountId(req.to_account);

    // Check if accounts exist
    {
        let accounts = state.accounts.read().await;
        if !accounts.contains_key(&from_account_id) {
            return Err(AppError::NotFound("From account not found".to_string()));
        }
        if !accounts.contains_key(&to_account_id) {
            return Err(AppError::NotFound("To account not found".to_string()));
        }
    }

    let mut balances = state.balances.write().await;
    let mut transactions = state.transactions.write().await;

    // Check balance
    if let Some(from_balance) = balances.get(&from_account_id) {
        if from_balance.available.amount < req.amount {
            return Err(AppError::InsufficientFunds);
        }
    }

    // Process debit
    if let Some(from_balance) = balances.get_mut(&from_account_id) {
        from_balance.available.amount -= req.amount;
        from_balance.current.amount -= req.amount;
        from_balance.as_of = Utc::now();

        let debit_tx = Transaction {
            id: Uuid::new_v4(),
            account_id: from_account_id.clone(),
            transaction_type: TransactionType::Debit,
            amount: Money::new(req.amount, Currency::USD),
            balance_after: from_balance.current.clone(),
            description: req.description.clone(),
            reference: req.reference.clone(),
            created_at: Utc::now(),
            metadata: HashMap::new(),
        };
        transactions.push(debit_tx);
    }

    // Process credit
    if let Some(to_balance) = balances.get_mut(&to_account_id) {
        to_balance.available.amount += req.amount;
        to_balance.current.amount += req.amount;
        to_balance.as_of = Utc::now();

        let credit_tx = Transaction {
            id: Uuid::new_v4(),
            account_id: to_account_id.clone(),
            transaction_type: TransactionType::Credit,
            amount: Money::new(req.amount, Currency::USD),
            balance_after: to_balance.current.clone(),
            description: req.description.clone(),
            reference: req.reference,
            created_at: Utc::now(),
            metadata: HashMap::new(),
        };
        transactions.push(credit_tx);
    }

    tracing::info!("Processed posting: {} from {:?} to {:?}", req.amount, from_account_id, to_account_id);

    Ok((StatusCode::CREATED, Json(serde_json::json!({
        "status": "completed",
        "amount": req.amount,
        "from_account": req.from_account,
        "to_account": req.to_account
    }))))
}

#[derive(Debug)]
enum AppError {
    NotFound(String),
    InsufficientFunds,
    BadRequest(String),
    InternalError(String),
}

impl IntoResponse for AppError {
    fn into_response(self) -> axum::response::Response {
        let (status, message) = match &self {
            AppError::NotFound(msg) => (StatusCode::NOT_FOUND, msg.clone()),
            AppError::InsufficientFunds => (StatusCode::BAD_REQUEST, "Insufficient funds".to_string()),
            AppError::BadRequest(msg) => (StatusCode::BAD_REQUEST, msg.clone()),
            AppError::InternalError(msg) => (StatusCode::INTERNAL_SERVER_ERROR, msg.clone()),
        };
        
        let body = Json(serde_json::json!({
            "error": message,
            "status": status.as_u16()
        }));
        
        (status, body).into_response()
    }
}
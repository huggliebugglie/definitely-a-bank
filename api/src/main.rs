use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::IntoResponse,
    routing::{get, post, put},
    Json, Router,
};
use core::{
    domain::*,
    error::CoreError,
    events::{EventStore, KafkaEventPublisher},
    ledger::{InMemoryLedger, Ledger},
    posting::PostingEngine,
    posting_engine::CorePostingEngine,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tower_http::cors::CorsLayer;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[derive(Clone)]
struct AppState {
    ledger: Arc<InMemoryLedger>,
    posting_engine: Arc<CorePostingEngine<InMemoryLedger>>,
    event_store: Arc<EventStore>,
    contract_loader: Arc<contracts::loader::ContractLoader>,
}

#[tokio::main]
async fn main() {
    tracing_subscriber::registry()
        .with(tracing_subscriber::EnvFilter::new(
            std::env::var("RUST_LOG").unwrap_or_else(|_| "info".into()),
        ))
        .with(tracing_subscriber::fmt::layer())
        .init();

    let ledger = Arc::new(InMemoryLedger::new());
    let posting_engine = Arc::new(CorePostingEngine::new(ledger.clone()));
    
    let kafka_brokers = std::env::var("KAFKA_BROKERS").unwrap_or_else(|_| "localhost:9092".to_string());
    let event_publisher = Arc::new(
        KafkaEventPublisher::new(&kafka_brokers, "core-banking".to_string())
            .expect("Failed to create Kafka publisher")
    );
    let event_store = Arc::new(EventStore::new(event_publisher));
    
    let contract_loader = Arc::new(contracts::loader::ContractLoader::new());

    let state = AppState {
        ledger,
        posting_engine,
        event_store,
        contract_loader,
    };

    let app = Router::new()
        .route("/health", get(health_check))
        .route("/accounts", post(create_account))
        .route("/accounts/:id", get(get_account))
        .route("/accounts/:id/balance", get(get_balance))
        .route("/accounts/:id/transactions", get(get_transactions))
        .route("/accounts/:id/status", put(update_account_status))
        .route("/postings", post(create_posting))
        .route("/products", post(register_product))
        .route("/products/:id/contract", post(upload_contract))
        .layer(CorsLayer::permissive())
        .with_state(state);

    let addr = "0.0.0.0:8080";
    tracing::info!("Core Banking API listening on {}", addr);
    
    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}

async fn health_check() -> impl IntoResponse {
    Json(serde_json::json!({
        "status": "healthy",
        "service": "core-banking-platform",
        "version": "0.1.0"
    }))
}

#[derive(Deserialize)]
struct CreateAccountRequest {
    customer_id: uuid::Uuid,
    product_id: String,
    parameters: std::collections::HashMap<String, serde_json::Value>,
    metadata: Option<std::collections::HashMap<String, String>>,
}

async fn create_account(
    State(state): State<AppState>,
    Json(req): Json<CreateAccountRequest>,
) -> Result<impl IntoResponse, AppError> {
    let account = Account {
        id: AccountId::new(),
        customer_id: CustomerId(req.customer_id),
        product_id: ProductId(req.product_id),
        status: AccountStatus::Pending,
        opened_at: chrono::Utc::now(),
        closed_at: None,
        parameters: req.parameters,
        metadata: req.metadata.unwrap_or_default(),
    };
    
    let created = state.ledger.create_account(account).await?;
    
    let event = core::events::EventStore::create_event(
        EventType::AccountOpened,
        format!("{:?}", created.id),
        serde_json::to_value(&created)?,
    );
    state.event_store.append(event).await?;
    
    Ok((StatusCode::CREATED, Json(created)))
}

async fn get_account(
    State(state): State<AppState>,
    Path(id): Path<uuid::Uuid>,
) -> Result<impl IntoResponse, AppError> {
    let account_id = AccountId(id);
    let account = state.ledger.get_account(&account_id).await?;
    Ok(Json(account))
}

async fn get_balance(
    State(state): State<AppState>,
    Path(id): Path<uuid::Uuid>,
) -> Result<impl IntoResponse, AppError> {
    let account_id = AccountId(id);
    let balance = state.ledger.get_balance(&account_id).await?;
    Ok(Json(balance))
}

#[derive(Deserialize)]
struct TransactionQuery {
    from: Option<chrono::DateTime<chrono::Utc>>,
    to: Option<chrono::DateTime<chrono::Utc>>,
    limit: Option<usize>,
}

async fn get_transactions(
    State(state): State<AppState>,
    Path(id): Path<uuid::Uuid>,
    Query(query): Query<TransactionQuery>,
) -> Result<impl IntoResponse, AppError> {
    let account_id = AccountId(id);
    let transactions = state.ledger
        .get_transactions(&account_id, query.from, query.to, query.limit)
        .await?;
    Ok(Json(transactions))
}

#[derive(Deserialize)]
struct UpdateStatusRequest {
    status: AccountStatus,
}

async fn update_account_status(
    State(state): State<AppState>,
    Path(id): Path<uuid::Uuid>,
    Json(req): Json<UpdateStatusRequest>,
) -> Result<impl IntoResponse, AppError> {
    let account_id = AccountId(id);
    state.ledger.update_account_status(&account_id, req.status).await?;
    
    let event = core::events::EventStore::create_event(
        if matches!(req.status, AccountStatus::Closed) {
            EventType::AccountClosed
        } else {
            EventType::ProductParameterChanged
        },
        format!("{:?}", account_id),
        serde_json::json!({ "new_status": req.status }),
    );
    state.event_store.append(event).await?;
    
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct CreatePostingRequest {
    instructions: Vec<PostingInstructionDto>,
    client_batch_id: Option<String>,
}

#[derive(Deserialize)]
struct PostingInstructionDto {
    from_account: uuid::Uuid,
    to_account: uuid::Uuid,
    amount: rust_decimal::Decimal,
    currency: Currency,
    client_transaction_id: Option<String>,
    metadata: Option<std::collections::HashMap<String, String>>,
}

async fn create_posting(
    State(state): State<AppState>,
    Json(req): Json<CreatePostingRequest>,
) -> Result<impl IntoResponse, AppError> {
    let instructions = req.instructions
        .into_iter()
        .map(|i| PostingInstruction {
            id: uuid::Uuid::new_v4(),
            instruction_type: PostingInstructionType::HardSettlement,
            from_account: AccountId(i.from_account),
            to_account: AccountId(i.to_account),
            amount: Money::new(i.amount, i.currency),
            value_date: chrono::Utc::now(),
            client_transaction_id: i.client_transaction_id,
            metadata: i.metadata.unwrap_or_default(),
        })
        .collect();
    
    let batch = PostingBatch {
        id: uuid::Uuid::new_v4(),
        instructions,
        client_batch_id: req.client_batch_id,
        value_date: chrono::Utc::now(),
        created_at: chrono::Utc::now(),
    };
    
    let result = state.posting_engine.process_posting(batch).await?;
    
    for transaction in &result.transactions {
        let event = core::events::EventStore::create_event(
            EventType::TransactionPosted,
            format!("{:?}", transaction.account_id),
            serde_json::to_value(transaction)?,
        );
        state.event_store.append(event).await?;
    }
    
    Ok((StatusCode::CREATED, Json(result)))
}

#[derive(Deserialize)]
struct RegisterProductRequest {
    id: String,
    name: String,
    description: String,
    product_type: core::product::ProductType,
    parameters: core::product::ProductParameters,
}

async fn register_product(
    State(_state): State<AppState>,
    Json(req): Json<RegisterProductRequest>,
) -> Result<impl IntoResponse, AppError> {
    let product = core::product::ProductDefinition {
        id: ProductId(req.id.clone()),
        name: req.name,
        description: req.description,
        product_type: req.product_type,
        smart_contract_path: format!("/contracts/{}.wasm", req.id),
        parameters: req.parameters,
        features: Vec::new(),
        metadata: std::collections::HashMap::new(),
    };
    
    Ok((StatusCode::CREATED, Json(product)))
}

#[derive(Deserialize)]
struct UploadContractRequest {
    wasm_bytes: Vec<u8>,
}

async fn upload_contract(
    State(state): State<AppState>,
    Path(product_id): Path<String>,
    Json(req): Json<UploadContractRequest>,
) -> Result<impl IntoResponse, AppError> {
    let path = format!("/tmp/{}.wasm", product_id);
    tokio::fs::write(&path, req.wasm_bytes).await
        .map_err(|e| AppError(CoreError::InternalError(e.to_string())))?;
    
    state.contract_loader.load_contract(&product_id, &path).await?;
    
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug)]
struct AppError(CoreError);

impl IntoResponse for AppError {
    fn into_response(self) -> axum::response::Response {
        let (status, message) = match &self.0 {
            CoreError::AccountNotFound(_) => (StatusCode::NOT_FOUND, self.0.to_string()),
            CoreError::ProductNotFound(_) => (StatusCode::NOT_FOUND, self.0.to_string()),
            CoreError::InsufficientBalance { .. } => (StatusCode::BAD_REQUEST, self.0.to_string()),
            CoreError::ValidationError(_) => (StatusCode::BAD_REQUEST, self.0.to_string()),
            CoreError::InvalidTransaction(_) => (StatusCode::BAD_REQUEST, self.0.to_string()),
            _ => (StatusCode::INTERNAL_SERVER_ERROR, "Internal server error".to_string()),
        };
        
        let body = Json(serde_json::json!({
            "error": message,
        }));
        
        (status, body).into_response()
    }
}

impl From<CoreError> for AppError {
    fn from(err: CoreError) -> Self {
        AppError(err)
    }
}
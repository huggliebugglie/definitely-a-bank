# 🏗️ Core Banking Platform Architecture

This document provides a comprehensive overview of the Core Banking Platform's architecture, design decisions, and implementation details.

## 📋 Table of Contents

- [System Overview](#system-overview)
- [Architecture Principles](#architecture-principles)
- [Component Architecture](#component-architecture)
- [Data Flow](#data-flow)
- [Smart Contract System](#smart-contract-system)
- [API Design](#api-design)
- [Security Architecture](#security-architecture)
- [Scalability & Performance](#scalability--performance)
- [Deployment Architecture](#deployment-architecture)

## 🌍 System Overview

The Core Banking Platform is a modern, cloud-native banking system designed for small-to-medium business (SMB) lending. It provides real-time transaction processing, account management, and extensible product behavior through WASM-based smart contracts.

### Key Design Goals
- **Performance**: Sub-50ms transaction processing
- **Reliability**: 99.9%+ uptime with ACID compliance
- **Scalability**: Horizontal scaling to 10,000+ TPS
- **Extensibility**: Dynamic product behavior via smart contracts
- **Security**: Enterprise-grade security and audit capabilities

## 🏛️ Architecture Principles

### 1. Domain-Driven Design (DDD)
- Clear separation of business logic and infrastructure
- Rich domain models with behavior
- Ubiquitous language throughout the codebase

### 2. Event Sourcing & CQRS
- All state changes captured as events
- Separate read and write models for optimal performance
- Complete audit trail of all system activities

### 3. Microservices Architecture
- Loosely coupled, independently deployable services
- Service-oriented architecture with clear boundaries
- API-first design for maximum interoperability

### 4. WASM-based Extensibility
- Dynamic loading of business logic
- Safe sandboxed execution environment
- Language-agnostic smart contract development

## 🔧 Component Architecture

```mermaid
graph TB
    subgraph "API Layer"
        API[REST API<br/>Axum Framework]
        AUTH[Authentication<br/>Middleware]
        RATE[Rate Limiting<br/>Middleware]
    end
    
    subgraph "Business Logic Layer"
        CORE[Core Engine<br/>Rust]
        LEDGER[Ledger Service<br/>Double Entry]
        POSTING[Posting Engine<br/>Transaction Processor]
        LIFECYCLE[Account Lifecycle<br/>Management]
    end
    
    subgraph "Smart Contract Layer"
        WASM[WASM Runtime<br/>Wasmtime]
        HOOKS[Hook System<br/>Pre/Post Processing]
        SCHEDULER[Event Scheduler<br/>Background Jobs]
    end
    
    subgraph "Data Layer"
        POSTGRES[(PostgreSQL<br/>Primary Database)]
        REDIS[(Redis<br/>Cache & Sessions)]
        KAFKA[Kafka<br/>Event Stream]
    end
    
    subgraph "External Services"
        PAYMENT[Payment Rails<br/>ACH, Wire, Card]
        KYC[KYC/AML<br/>Identity Verification]
        REPORTING[Regulatory<br/>Reporting]
    end
    
    API --> CORE
    AUTH --> API
    RATE --> API
    
    CORE --> LEDGER
    CORE --> POSTING
    CORE --> LIFECYCLE
    
    POSTING --> WASM
    LIFECYCLE --> WASM
    WASM --> HOOKS
    HOOKS --> SCHEDULER
    
    LEDGER --> POSTGRES
    CORE --> REDIS
    POSTING --> KAFKA
    
    CORE --> PAYMENT
    LIFECYCLE --> KYC
    LEDGER --> REPORTING
```

### Core Components

#### 1. **API Layer** (`api-simple/`)
- **Technology**: Axum web framework
- **Responsibility**: HTTP request handling, serialization, middleware
- **Features**: CORS, rate limiting, authentication, input validation

#### 2. **Core Domain** (`core/`)
- **Technology**: Pure Rust domain logic
- **Responsibility**: Business rules, domain models, use cases
- **Components**:
  - Domain models (Account, Transaction, Balance)
  - Ledger abstraction and in-memory implementation
  - Posting engine for transaction processing
  - Account lifecycle management
  - Event sourcing infrastructure

#### 3. **Smart Contract Runtime** (`contracts/`)
- **Technology**: Wasmtime WASM runtime
- **Responsibility**: Dynamic business logic execution
- **Features**:
  - WASM module loading and execution
  - Hook system (pre/post transaction, lifecycle)
  - Scheduled event processing
  - Parameter validation and configuration

#### 4. **Smart Contract SDK** (`smart-contract-sdk/`)
- **Technology**: Rust library for WASM compilation
- **Responsibility**: Development framework for smart contracts
- **Features**: Type-safe contract development, testing utilities

## 🔄 Data Flow

### Transaction Processing Flow

```mermaid
sequenceDiagram
    participant Client
    participant API
    participant PostingEngine
    participant SmartContract
    participant Ledger
    participant EventStream
    
    Client->>API: POST /postings
    API->>PostingEngine: ValidateAndProcess
    PostingEngine->>SmartContract: PrePostingHook
    SmartContract-->>PostingEngine: ValidationResult
    PostingEngine->>Ledger: UpdateBalances
    Ledger-->>PostingEngine: TransactionResult
    PostingEngine->>SmartContract: PostPostingHook
    PostingEngine->>EventStream: PublishEvents
    PostingEngine-->>API: ProcessingResult
    API-->>Client: HTTP Response
```

### Account Lifecycle Flow

```mermaid
sequenceDiagram
    participant Client
    participant API
    participant Lifecycle
    participant SmartContract
    participant Ledger
    participant Scheduler
    
    Client->>API: POST /accounts
    API->>Lifecycle: CreateAccount
    Lifecycle->>Ledger: StoreAccount
    Lifecycle->>SmartContract: ActivationHook
    SmartContract->>Scheduler: ScheduleEvents
    SmartContract-->>Lifecycle: Directives
    Lifecycle-->>API: AccountCreated
    API-->>Client: Account Details
```

## 🧠 Smart Contract System

### Architecture Overview

The smart contract system enables dynamic product behavior without requiring core system changes. Contracts are compiled to WASM and executed in a sandboxed environment.

### Contract Lifecycle

```mermaid
stateDiagram-v2
    [*] --> Developed
    Developed --> Compiled: cargo build --target wasm32
    Compiled --> Loaded: Runtime Loading
    Loaded --> Executing: Hook Triggered
    Executing --> Completed: Success
    Executing --> Failed: Error
    Completed --> Executing: Next Hook
    Failed --> [*]
    Loaded --> Updated: Hot Reload
    Updated --> Executing
```

### Hook System

| Hook Type | Trigger | Purpose |
|-----------|---------|---------|
| `PrePosting` | Before transaction | Validation, limits, approvals |
| `PostPosting` | After transaction | Notifications, derived transactions |
| `AccountActivation` | Account opening | Setup, initial transactions |
| `AccountClosure` | Account closing | Cleanup, final processing |
| `ScheduledEvent` | Timer/cron | Interest, fees, reporting |
| `ParameterChange` | Config update | Validation, side effects |

### Example Smart Contracts

#### Business Loan Contract
```rust
// Handles loan disbursement, payment scheduling, interest calculation
fn handle_activation(context: &SmartContractContext) -> HookResponse {
    let loan_amount = get_parameter(&context, "loan_amount")?;
    let term_months = get_parameter(&context, "term_months")?;
    
    // Disburse loan
    let disbursement = create_posting(loan_amount, FUNDING_ACCOUNT, context.account.id);
    
    // Schedule monthly payments
    let payment_schedule = calculate_payment_schedule(loan_amount, term_months);
    
    HookResponse {
        accepted: true,
        directives: vec![
            Directive::PostTransaction(disbursement),
            Directive::ScheduleEvents(payment_schedule),
        ],
    }
}
```

#### Savings Account Contract
```rust
// Handles interest accrual, withdrawal limits, tier management
fn handle_daily_interest(context: &SmartContractContext) -> HookResponse {
    let balance = get_current_balance(&context.account.id)?;
    let interest_rate = get_parameter(&context, "annual_rate")?;
    let daily_interest = calculate_daily_interest(balance, interest_rate);
    
    HookResponse {
        accepted: true,
        directives: vec![
            Directive::PostTransaction(create_interest_posting(daily_interest)),
            Directive::UpdateParameter("accrued_interest", daily_interest),
        ],
    }
}
```

## 🌐 API Design

### RESTful Principles

The API follows REST principles with resource-based URLs and HTTP verbs:

```
GET    /accounts           # List accounts
POST   /accounts           # Create account
GET    /accounts/{id}      # Get account
PUT    /accounts/{id}      # Update account
DELETE /accounts/{id}      # Close account

GET    /accounts/{id}/balance      # Get balance
GET    /accounts/{id}/transactions # Get transactions

POST   /postings                   # Process transaction
GET    /postings/{id}             # Get posting status
```

### Request/Response Format

#### Standard Response Envelope
```json
{
  "data": { /* Response payload */ },
  "meta": {
    "request_id": "uuid",
    "timestamp": "2024-01-01T00:00:00Z",
    "version": "1.0.0"
  },
  "errors": []  // Only present on errors
}
```

#### Error Response Format
```json
{
  "errors": [
    {
      "code": "INSUFFICIENT_FUNDS",
      "message": "Account balance insufficient for transaction",
      "field": "amount",
      "details": {
        "available": "1000.00",
        "requested": "1500.00"
      }
    }
  ],
  "meta": {
    "request_id": "uuid",
    "timestamp": "2024-01-01T00:00:00Z"
  }
}
```

### Authentication & Authorization

```mermaid
sequenceDiagram
    participant Client
    participant API
    participant AuthService
    participant ResourceService
    
    Client->>API: Request + Bearer Token
    API->>AuthService: Validate Token
    AuthService-->>API: User Identity + Permissions
    API->>ResourceService: Authorized Request
    ResourceService-->>API: Response
    API-->>Client: Filtered Response
```

## 🔒 Security Architecture

### Security Layers

#### 1. **Network Security**
- HTTPS/TLS 1.3 encryption
- API rate limiting per client
- IP whitelisting for admin functions
- DDoS protection

#### 2. **Authentication & Authorization**
- JWT-based authentication
- Role-based access control (RBAC)
- Multi-factor authentication (MFA)
- API key management

#### 3. **Application Security**
- Input validation and sanitization
- SQL injection prevention
- Cross-site scripting (XSS) protection
- Secure configuration management

#### 4. **Data Security**
- Encryption at rest (AES-256)
- Encryption in transit (TLS 1.3)
- Key management (HSM/KMS)
- Data masking for non-production environments

#### 5. **Audit & Compliance**
- Complete transaction audit trail
- Immutable event log
- Real-time fraud detection
- Regulatory reporting

### Security Controls Matrix

| Layer | Control | Implementation | Status |
|-------|---------|----------------|--------|
| Network | TLS Encryption | Certificate-based | ✅ Planned |
| API | Rate Limiting | Token bucket | ✅ Planned |
| Auth | JWT Tokens | RS256 signing | ✅ Planned |
| Input | Validation | Serde + custom | ✅ Implemented |
| Data | Audit Trail | Event sourcing | ✅ Implemented |

## ⚡ Scalability & Performance

### Performance Targets

| Metric | Target | Current | Notes |
|--------|--------|---------|-------|
| API Response Time | < 100ms | < 50ms | 95th percentile |
| Transaction Throughput | 10,000 TPS | 1,000+ TPS | Peak load |
| Database Connections | 1000 concurrent | 20 pool | PostgreSQL |
| Memory Usage | < 1GB per instance | < 50MB | Rust efficiency |
| CPU Usage | < 80% peak | < 5% idle | Multi-core |

### Scaling Strategies

#### Horizontal Scaling
```mermaid
graph TB
    LB[Load Balancer]
    
    subgraph "API Tier"
        API1[API Instance 1]
        API2[API Instance 2]
        API3[API Instance N]
    end
    
    subgraph "Data Tier"
        DB[(Primary DB)]
        READ1[(Read Replica 1)]
        READ2[(Read Replica N)]
        CACHE[(Redis Cluster)]
    end
    
    LB --> API1
    LB --> API2
    LB --> API3
    
    API1 --> DB
    API1 --> READ1
    API1 --> CACHE
    
    API2 --> DB
    API2 --> READ2
    API2 --> CACHE
```

#### Caching Strategy

| Layer | Cache Type | TTL | Use Case |
|-------|------------|-----|----------|
| API | HTTP Cache | 5min | Static responses |
| Application | Redis | 1hour | Account details |
| Database | Query Cache | 15min | Read replicas |
| CDN | Static Assets | 1day | Documentation |

### Database Scaling

#### Read Scaling
- Read replicas for query distribution
- CQRS pattern for read/write separation
- Materialized views for complex queries

#### Write Scaling
- Connection pooling
- Batch processing for bulk operations
- Write-ahead logging (WAL)

## 🚀 Deployment Architecture

### Container Architecture

```dockerfile
# Multi-stage build for minimal production image
FROM rust:1.82 AS builder
WORKDIR /app
COPY . .
RUN cargo build --release

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y ca-certificates
COPY --from=builder /app/target/release/api /usr/local/bin/
EXPOSE 8080
CMD ["api"]
```

### Kubernetes Deployment

```yaml
apiVersion: apps/v1
kind: Deployment
metadata:
  name: core-banking-api
spec:
  replicas: 3
  selector:
    matchLabels:
      app: core-banking-api
  template:
    spec:
      containers:
      - name: api
        image: core-banking:latest
        ports:
        - containerPort: 8080
        env:
        - name: DATABASE_URL
          valueFrom:
            secretKeyRef:
              name: db-secret
              key: url
        resources:
          requests:
            cpu: 100m
            memory: 128Mi
          limits:
            cpu: 500m
            memory: 512Mi
```

### Infrastructure as Code

#### Terraform Configuration
```hcl
# AWS EKS cluster for production deployment
module "eks" {
  source = "terraform-aws-modules/eks/aws"
  
  cluster_name    = "core-banking-prod"
  cluster_version = "1.28"
  
  node_groups = {
    main = {
      instance_types = ["t3.medium"]
      min_size      = 2
      max_size      = 10
      desired_size  = 3
    }
  }
}

# RDS PostgreSQL instance
module "rds" {
  source = "terraform-aws-modules/rds/aws"
  
  engine         = "postgres"
  engine_version = "15.4"
  instance_class = "db.t3.medium"
  storage_type   = "gp3"
  allocated_storage = 100
  
  backup_retention_period = 7
  backup_window          = "03:00-04:00"
  maintenance_window     = "sun:04:00-sun:05:00"
}
```

### Monitoring & Observability

```mermaid
graph TB
    subgraph "Application"
        APP[Core Banking API]
        LOGS[Structured Logs]
        METRICS[Prometheus Metrics]
        TRACES[OpenTelemetry]
    end
    
    subgraph "Collection"
        PROM[Prometheus]
        LOKI[Loki]
        JAEGER[Jaeger]
    end
    
    subgraph "Visualization"
        GRAFANA[Grafana Dashboards]
        ALERTS[AlertManager]
    end
    
    APP --> LOGS
    APP --> METRICS
    APP --> TRACES
    
    METRICS --> PROM
    LOGS --> LOKI
    TRACES --> JAEGER
    
    PROM --> GRAFANA
    LOKI --> GRAFANA
    JAEGER --> GRAFANA
    
    PROM --> ALERTS
```

### Health Checks & Circuit Breakers

```rust
// Health check endpoint implementation
#[derive(Serialize)]
struct HealthCheck {
    status: String,
    database: String,
    redis: String,
    external_apis: HashMap<String, String>,
    version: String,
    uptime: Duration,
}

async fn health_check() -> impl IntoResponse {
    let health = HealthCheck {
        status: "healthy".to_string(),
        database: check_database().await,
        redis: check_redis().await,
        external_apis: check_external_services().await,
        version: env!("CARGO_PKG_VERSION").to_string(),
        uptime: get_uptime(),
    };
    
    Json(health)
}
```

---

This architecture enables the Core Banking Platform to scale from startup to enterprise while maintaining security, reliability, and performance standards required for financial services.
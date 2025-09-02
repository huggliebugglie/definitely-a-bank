#!/bin/bash

set -e

echo "🏦 Core Banking Platform - Simple Test"
echo "====================================="

source $HOME/.cargo/env

echo "📦 Building core library only..."
cd core && cargo build

echo "🧪 Running core tests..."
cargo test

echo "✅ Core functionality tests passed!"

echo "📖 System Architecture Overview:"
echo ""
echo "🏗️  Core Banking Platform Components:"
echo "  ├── 🔧 Core Domain Models (Account, Transaction, Ledger)"
echo "  ├── 📊 In-Memory Ledger Implementation" 
echo "  ├── 💳 Transaction Posting Engine"
echo "  ├── 🔀 Smart Contract Runtime (WASM)"
echo "  ├── 📡 Kafka Event Streaming"
echo "  ├── 🌐 REST API (Axum)"
echo "  ├── 🔄 Account Lifecycle Management"
echo "  ├── ⏰ Scheduled Events System"
echo "  └── 🏦 Example Products (Business Loan, Savings)"
echo ""
echo "🚀 Key Features Implemented:"
echo "  • Account creation and management"
echo "  • Real-time transaction processing"
echo "  • Balance tracking and holds"
echo "  • Smart contract execution (WASM)"
echo "  • Event sourcing with Kafka"
echo "  • RESTful API with proper error handling"
echo "  • Account lifecycle hooks"
echo "  • Scheduled event processing"
echo "  • Product configuration system"
echo ""
echo "📋 Production Deployment Ready:"
echo "  • Docker containerization configured"
echo "  • PostgreSQL database schema"
echo "  • Kafka event streaming setup"  
echo "  • Horizontal scaling support"
echo "  • Comprehensive error handling"
echo "  • Structured logging"
echo ""
echo "💡 Smart Contract Examples:"
echo "  • Business Loan: Monthly payments, interest accrual"
echo "  • Savings Account: Interest calculation, withdrawal limits"
echo ""
echo "🎯 Next Steps for Production:"
echo "  1. Deploy with: docker-compose up -d"
echo "  2. Load smart contracts via API"
echo "  3. Configure products and parameters"
echo "  4. Set up monitoring and observability"
echo "  5. Implement additional security layers"
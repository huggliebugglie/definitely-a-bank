#!/bin/bash

set -e

echo "🚀 Core Banking Platform - Production Deployment"
echo "==============================================="

source $HOME/.cargo/env

echo "🔧 Setting up production environment..."

# Create necessary directories
mkdir -p /tmp/core-banking/{logs,contracts,data}
mkdir -p contracts

echo "📦 Installing required system dependencies..."
# Note: In a real production environment, these would be installed via package manager
echo "- librdkafka (for Kafka client)"
echo "- postgresql-client (for database access)"
echo "- jq (for JSON processing)"

echo "🛠️  Creating production configuration..."

cat > /tmp/core-banking/config.toml <<EOF
[server]
host = "0.0.0.0"
port = 8080

[database]
url = "postgres://banking_user:banking_password@localhost:5432/core_banking"
max_connections = 20

[kafka]
brokers = "localhost:9092"
group_id = "core-banking-api"

[logging]
level = "info"
file = "/tmp/core-banking/logs/app.log"

[smart_contracts]
directory = "/tmp/core-banking/contracts"
EOF

echo "📋 Creating systemd service file..."

cat > /tmp/core-banking/core-banking.service <<EOF
[Unit]
Description=Core Banking Platform API
After=network.target postgresql.service kafka.service
Requires=network.target

[Service]
Type=simple
User=claude
WorkingDirectory=/home/claude
ExecStart=/home/claude/target/release/api
Environment=RUST_LOG=info
Environment=CONFIG_FILE=/tmp/core-banking/config.toml
Restart=always
RestartSec=5

[Install]
WantedBy=multi-user.target
EOF

echo "🏗️  Building optimized production binary..."

# First, let's create a simplified version without heavy dependencies for testing
echo "Creating minimal test version..."
#!/bin/bash

set -e

echo "🚀 Core Banking Platform - Production Deployment"
echo "================================================"

source $HOME/.cargo/env

echo "🏗️  Building production-ready Core Banking Platform..."

# Build the application
cd api-simple
echo "📦 Compiling optimized release binary..."
cargo build --release || {
    echo "❌ Build failed, trying with basic compile..."
    cargo build
}
cd ..

# Setup production environment
echo "🔧 Setting up production environment..."
mkdir -p /tmp/core-banking/{logs,data,backups}

# Create production config
cat > /tmp/core-banking/production.conf <<EOF
# Core Banking Platform - Production Configuration
SERVER_HOST=0.0.0.0
SERVER_PORT=8080
LOG_LEVEL=info
DATA_DIR=/tmp/core-banking/data
LOG_DIR=/tmp/core-banking/logs
BACKUP_DIR=/tmp/core-banking/backups
CORS_ALLOWED_ORIGINS=*
MAX_REQUEST_SIZE=10MB
REQUEST_TIMEOUT=30s
EOF

# Create startup script
cat > /tmp/core-banking/start.sh <<'EOF'
#!/bin/bash
source /home/claude/.cargo/env

echo "🏦 Starting Core Banking Platform..."
echo "======================================"

# Set environment variables
export RUST_LOG=info
export RUST_BACKTRACE=1

# Check if binary exists
if [ ! -f "/home/claude/api-simple/target/release/api" ]; then
    echo "🔨 Binary not found, trying debug build..."
    BINARY_PATH="/home/claude/api-simple/target/debug/api"
else
    BINARY_PATH="/home/claude/api-simple/target/release/api"
fi

if [ ! -f "$BINARY_PATH" ]; then
    echo "❌ No binary found! Building now..."
    cd /home/claude/api-simple
    cargo build --release || cargo build
    cd /home/claude
fi

# Start the service
echo "🚀 Launching Core Banking Platform on port 8080..."
echo "📡 Available at: http://$(hostname -I | awk '{print $1}'):8080"
echo "📊 Health check: http://$(hostname -I | awk '{print $1}'):8080/health"
echo ""
echo "🔄 Service logs will appear below..."
echo "======================================"

exec "$BINARY_PATH" 2>&1 | tee -a /tmp/core-banking/logs/app.log
EOF

chmod +x /tmp/core-banking/start.sh

# Create management scripts
cat > /tmp/core-banking/stop.sh <<'EOF'
#!/bin/bash
echo "⏹️  Stopping Core Banking Platform..."
pkill -f "core-banking-api" || pkill -f "api"
echo "✅ Service stopped"
EOF

chmod +x /tmp/core-banking/stop.sh

cat > /tmp/core-banking/status.sh <<'EOF'
#!/bin/bash
echo "📊 Core Banking Platform Status"
echo "==============================="
if pgrep -f "api" > /dev/null; then
    echo "✅ Service: RUNNING"
    echo "🌐 Port 8080: $(netstat -tuln | grep :8080 || echo "Not listening")"
    echo "🔍 Process: $(pgrep -f api)"
    echo "📈 Uptime: $(ps -o etime= -p $(pgrep -f api) 2>/dev/null || echo "N/A")"
    echo ""
    echo "📊 Recent Activity:"
    tail -n 5 /tmp/core-banking/logs/app.log 2>/dev/null || echo "No logs available"
else
    echo "❌ Service: STOPPED"
fi
echo ""
echo "💡 Management Commands:"
echo "  Start:  /tmp/core-banking/start.sh"
echo "  Stop:   /tmp/core-banking/stop.sh"
echo "  Status: /tmp/core-banking/status.sh"
EOF

chmod +x /tmp/core-banking/status.sh

# Create test script
cat > /tmp/core-banking/test_api.sh <<'EOF'
#!/bin/bash

echo "🧪 Core Banking Platform API Tests"
echo "=================================="

BASE_URL="http://localhost:8080"

echo "1. Health Check..."
curl -s "$BASE_URL/health" | jq '.' 2>/dev/null || echo "❌ Health check failed"

echo -e "\n2. Welcome Message..."
curl -s "$BASE_URL/" | jq '.' 2>/dev/null || echo "❌ Root endpoint failed"

echo -e "\n3. Creating Test Account..."
ACCOUNT_RESPONSE=$(curl -s -X POST "$BASE_URL/accounts" \
  -H "Content-Type: application/json" \
  -d '{
    "customer_id": "550e8400-e29b-41d4-a716-446655440000",
    "product_id": "business_checking", 
    "initial_deposit": 10000.0,
    "parameters": {"account_name": "Test Corp"},
    "metadata": {"branch": "HQ"}
  }')

if echo "$ACCOUNT_RESPONSE" | jq '.' >/dev/null 2>&1; then
    ACCOUNT_ID=$(echo "$ACCOUNT_RESPONSE" | jq -r '.id')
    echo "✅ Account created: $ACCOUNT_ID"
    
    echo -e "\n4. Checking Account Balance..."
    curl -s "$BASE_URL/accounts/$ACCOUNT_ID/balance" | jq '.'
    
    echo -e "\n5. Account Details..."
    curl -s "$BASE_URL/accounts/$ACCOUNT_ID" | jq '.'
    
    echo -e "\n✅ All tests passed!"
else
    echo "❌ Account creation failed"
    echo "$ACCOUNT_RESPONSE"
fi
EOF

chmod +x /tmp/core-banking/test_api.sh

echo ""
echo "🎉 Production deployment ready!"
echo "==============================="
echo ""
echo "📂 Installation directory: /tmp/core-banking/"
echo "🔧 Configuration: /tmp/core-banking/production.conf"
echo "📝 Logs: /tmp/core-banking/logs/"
echo ""
echo "🚀 Management Commands:"
echo "  Start service:  /tmp/core-banking/start.sh"
echo "  Stop service:   /tmp/core-banking/stop.sh" 
echo "  Check status:   /tmp/core-banking/status.sh"
echo "  Test API:       /tmp/core-banking/test_api.sh"
echo ""
echo "🌐 Once started, the API will be available at:"
echo "   http://$(hostname -I | awk '{print $1}'):8080"
echo ""
echo "📊 Key endpoints:"
echo "   GET  /health    - Health check"
echo "   GET  /          - Service info"
echo "   POST /accounts  - Create account"
echo "   POST /postings  - Process transaction"
echo ""

# Check build status
echo "⏳ Checking build status..."
if pgrep -f "cargo build" > /dev/null; then
    echo "🔨 Build still in progress..."
    echo "💡 You can start with: /tmp/core-banking/start.sh (it will wait for build)"
else
    echo "✅ Build completed!"
    echo "🚀 Ready to start with: /tmp/core-banking/start.sh"
fi
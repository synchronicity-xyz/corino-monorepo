#!/bin/bash

# Start script that runs both the simulator and the key-retrieval service

set -e

echo "🚀 Starting dstack simulator and key-retrieval service..."
echo ""

# Check if .env file exists
if [ ! -f ".env" ]; then
    echo "📋 Creating .env file from example..."
    cp .env.example .env
    echo "✅ Created .env file"
else
    echo "✅ Found .env file"
fi

# Function to cleanup background processes
cleanup() {
    echo "🛑 Shutting down services..."
    if [ ! -z "$SIMULATOR_PID" ]; then
        kill $SIMULATOR_PID 2>/dev/null || true
        echo "✅ Simulator stopped"
    fi
    if [ ! -z "$SERVICE_PID" ]; then
        kill $SERVICE_PID 2>/dev/null || true
        echo "✅ Key-retrieval service stopped"
    fi
    exit 0
}

# Set up trap for cleanup
trap cleanup SIGINT SIGTERM

# Check if dstack directory exists
if [ ! -d "../../../dstack/sdk/simulator" ]; then
    echo "❌ Dstack simulator directory not found at ../../dstack/sdk/simulator"
    echo "💡 Please ensure the dstack repository is cloned and built in the parent directory"
    exit 1
fi

# Start the simulator in the background
echo "🔧 Starting dstack simulator..."
cd ../../../dstack/sdk/simulator

# Check if simulator executable exists
if [ ! -f "./dstack-simulator" ]; then
    echo "🔨 Building simulator first..."
    chmod +x build.sh
    ./build.sh
fi

./dstack-simulator &
SIMULATOR_PID=$!

# Wait a moment for simulator to start
sleep 2

# Go back to key-retrieval directory
cd - > /dev/null

# Check if simulator socket exists
SOCKET_PATH="../../../dstack/sdk/simulator/dstack.sock"
WAIT_COUNT=0
while [ ! -S "$SOCKET_PATH" ] && [ $WAIT_COUNT -lt 10 ]; do
    echo "⏳ Waiting for simulator socket to be ready..."
    sleep 1
    WAIT_COUNT=$((WAIT_COUNT + 1))
done

if [ ! -S "$SOCKET_PATH" ]; then
    echo "❌ Simulator socket not found after waiting. Check simulator startup."
    cleanup
    exit 1
fi

echo "✅ Simulator is ready"

# Start the key-retrieval service
echo "🚀 Starting key-retrieval service..."
cargo run &
SERVICE_PID=$!

echo "✅ Services started!"
echo "📊 Simulator PID: $SIMULATOR_PID"
echo "📊 Service PID: $SERVICE_PID"
echo ""
echo "🌐 Service available at: http://localhost:3001"
echo "🔌 WebSocket will connect to: ws://localhost:12346/sequencer/events/ws"
echo ""
echo "📋 Useful endpoints:"
echo "  Health check: http://localhost:3001/health"
echo "  Status:       http://localhost:3001/status"
echo ""
echo "🧪 Test commands:"
echo "  python3 test_simulator_setup.py"
echo "  python3 test_slot_functionality.py"
echo ""
echo "⚠️  Note: Make sure nebula-rollup is running at port 12346 for WebSocket connection"
echo ""
echo "Press Ctrl+C to stop all services"

# Wait for services to run
wait
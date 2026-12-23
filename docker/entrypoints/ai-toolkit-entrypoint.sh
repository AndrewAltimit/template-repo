#!/bin/bash
set -e

# Start AI Toolkit web UI in background
echo "Starting AI Toolkit Web UI on port 8675..."
cd /ai-toolkit/ui
npm start &
AI_TOOLKIT_PID=$!

# Wait for the web UI to be ready (with timeout)
echo "Waiting for AI Toolkit UI to be available on port 8675..."
MAX_ATTEMPTS=30  # 30 attempts * 2 seconds = 60 seconds max wait
ATTEMPT=0
while ! curl -s http://localhost:8675/ > /dev/null 2>&1; do
    ATTEMPT=$((ATTEMPT + 1))
    if [ $ATTEMPT -ge $MAX_ATTEMPTS ]; then
        echo "ERROR: AI Toolkit UI failed to start after 60 seconds"
        kill $AI_TOOLKIT_PID 2>/dev/null
        exit 1
    fi
    echo -n "."
    sleep 2
done
echo " AI Toolkit UI is ready!"

# Start MCP server (Rust binary)
echo "Starting AI Toolkit MCP Server on port 8020..."
cd /workspace
mcp-ai-toolkit --mode http --host 0.0.0.0 --port 8020 &
MCP_PID=$!

# Keep container running and handle shutdown
trap 'kill $AI_TOOLKIT_PID $MCP_PID; exit' SIGTERM SIGINT

echo "AI Toolkit Web UI: http://0.0.0.0:8675"
echo "AI Toolkit MCP Server: http://0.0.0.0:8020"

# Stop the container when either process ends, so that Docker restarts both
status=0
wait -n $AI_TOOLKIT_PID $MCP_PID || status=$?
echo "ERROR: AI Toolkit or its MCP server exited (status $status)" >&2
kill $AI_TOOLKIT_PID $MCP_PID 2>/dev/null || true
exit 1

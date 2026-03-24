# Key Retrieval Service

A Rust-based service for retrieving and decrypting keys using the Lit Protocol and Dstack SDK.

## Docker Deployment

### Quick Start

1. **Copy environment configuration:**
   ```bash
   cp .env.example .env
   # Edit .env with your configuration
   ```

2. **Build and run with Docker Compose:**
   ```bash
   docker-compose up -d
   ```

3. **Check service health:**
   ```bash
   curl http://localhost:3001/health
   ```

### Manual Docker Build

1. **Build the Docker image:**
   ```bash
   docker build -t key-retrieval .
   ```

2. **Run the container:**
   ```bash
   docker run -d \
     --name key-retrieval \
     -p 3001:3001 \
     -e API_ENDPOINT=http://localhost:3000 \
     -e LIT_NETWORK=datil-dev \
     -e CHAIN=baseSepolia \
     -e DSTACK_KEY_ID=eth-wallet \
     key-retrieval
   ```

### Environment Variables

| Variable | Description | Default |
|----------|-------------|---------|
| `PORT` | Server port | `3001` |
| `API_ENDPOINT` | API endpoint URL | `http://localhost:3000` |
| `API_KEY` | API authentication key | None |
| `LIT_NETWORK` | Lit Protocol network | `datil-dev` |
| `CHAIN` | Blockchain network | `baseSepolia` |
| `DSTACK_KEY_ID` | Dstack key identifier | `eth-wallet` |
| `DSTACK_URL` | Dstack service URL | None |
| `WEBHOOK_AUTH_KEY` | Webhook authentication key | None |
| `RUST_LOG` | Logging level | `info` |

### API Endpoints

- `GET /health` - Health check endpoint
- `GET /status` - Service status and configuration
- `GET /keys` - List available keys
- `GET /keys/{key_id}` - Retrieve and decrypt a specific key
- `POST /webhook` - Webhook endpoint for key notifications
- `POST /refresh-session` - Refresh session signatures

### Development

#### Local Development with Docker

1. **Run in development mode:**
   ```bash
   docker-compose -f docker-compose.yml -f docker-compose.dev.yml up
   ```

2. **View logs:**
   ```bash
   docker-compose logs -f key-retrieval
   ```

3. **Stop services:**
   ```bash
   docker-compose down
   ```

#### Building from Source

1. **Install Rust and dependencies:**
   ```bash
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   ```

2. **Build the project:**
   ```bash
   cargo build --release
   ```

3. **Run locally:**
   ```bash
   cargo run
   ```

### Production Deployment

For production deployment, consider:

1. **Use specific image tags:**
   ```bash
   docker build -t key-retrieval:v1.0.0 .
   ```

2. **Configure resource limits:**
   ```yaml
   deploy:
     resources:
       limits:
         cpus: '0.5'
         memory: 512M
       reservations:
         cpus: '0.25'
         memory: 256M
   ```

3. **Use secrets management for sensitive environment variables**

4. **Configure proper logging and monitoring**

5. **Set up proper health checks and restart policies**

### Troubleshooting

- **Container won't start:** Check environment variables and logs with `docker logs <container-name>`
- **Health check failing:** Ensure the service is binding to all interfaces (`0.0.0.0`) not just localhost
- **Permission errors:** The container runs as non-root user `appuser` for security

### Security Considerations

- The Docker image runs as a non-root user for security
- Sensitive configuration should be provided via environment variables or secrets
- Consider using Docker secrets or external secret management in production
- The health check endpoint is unauthenticated by design
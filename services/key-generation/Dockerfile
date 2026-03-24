# Build stage
FROM rust:1.89 as builder

# Set working directory
WORKDIR /app

# Copy Cargo.toml and Cargo.lock first for better layer caching
COPY Cargo.toml Cargo.lock ./

# Create a dummy src/main.rs to cache dependencies
RUN mkdir src && echo "fn main() {}" > src/main.rs

# Build dependencies (this will be cached unless Cargo.toml changes)
RUN cargo build --release && rm -rf src

# Copy source code
COPY src ./src

# Build the application
RUN cargo build --release

# Runtime stage
FROM debian:bookworm-slim

# Install required runtime dependencies
RUN apt-get update && apt-get install -y \
    ca-certificates \
    && rm -rf /var/lib/apt/lists/*

# Create a non-root user
RUN useradd -m -u 1000 appuser

# Set working directory
WORKDIR /app

# Copy the binary from builder stage
COPY --from=builder /app/target/release/key-generation-rust .

# Copy any additional files if needed
# COPY .env.example .env

# Change ownership to appuser
RUN chown -R appuser:appuser /app

# Switch to non-root user
USER appuser

# Expose port (configurable via HTTP_PORT environment variable)
EXPOSE 3000

# Set default environment variables
ENV RUST_LOG=info
ENV KEY_GENERATION_INTERVAL_MS=60000
ENV LIT_NETWORK=datil-dev
ENV GENERATION_ADAPTER=aes256
ENV ACCESS_CONTROL_ADAPTER=lit-protocol
ENV STORAGE_ADAPTER=console
ENV BROADCAST_ADAPTER=console
ENV ENABLE_HTTP_SERVER=true
ENV HTTP_PORT=3000

# Run the application
CMD ["./key-generation-rust"]
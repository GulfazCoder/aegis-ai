# Aegis AI

A personal, secure, multi-device AI operating system built with a Rust control plane (`aegis-core`, `aegis-gateway`), Google Gemini for intelligence, Hermes Agent for bounded autonomous execution, and Windows / Kali Linux / Android clients.

## Documentation

- [Product Requirements (PRD)](docs/Aegis_PRD.md)
- [Technical Specification](docs/Aegis_TechSpec.md)
- [Data Schema](docs/Schema.md)
- [Application Flow](docs/Appflow.md)
- [Implementation Plan](docs/ImplementationPlan.md)
- [Engineering & Security Rules](docs/Rules.md)
- [Project Tracker](docs/tracker.md)

## Quick Start (M0 — Foundation)

1. Copy `.env.example` to `.env` and fill in local values (never commit `.env`).
2. Start local PostgreSQL & Redis (when Docker is available):
   ```sh
   docker compose -f deploy/compose/docker-compose.yml up -d
   ```
3. Run workspace checks & tests:
   ```sh
   cargo fmt --all -- --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   ```
4. Run the gateway:
   ```sh
   cargo run -p aegis-gateway
   ```
5. Verify health:
   - `GET http://127.0.0.1:8080/health/live`
   - `GET http://127.0.0.1:8080/health/ready`

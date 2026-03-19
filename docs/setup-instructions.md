# Setup Instructions

Ready to start developing or running RCMail locally? This guide explains how to bootstrap the application stack using Docker Compose and the Rust toolchain.

## Prerequisites

Ensure you have the following installed on your host machine:

1. **Rust Toolchain**: Install `rustup` via [rustup.rs](https://rustup.rs). Ensure you are running a recent version of Rust (`1.70.0` or higher).
2. **Node.js**: Install Node.js `v20+` or newer to build the Next.js frontend.
3. **Docker Desktop & Docker Compose**: Used to run isolation-friendly databases and external services locally.
4. **Git Bash / POSIX Shell**: Useful for running `.sh` scripts if you are on Windows.

## 1. Environment Configuration

Begin by navigating to the repository root directory. You must supply an environment profile.

```bash
cp .env.example .env
``` 

*Crucial Step for Native Execution:* By default, the Rust application assumes it's running inside the Docker network. If you are running the databases in Docker but the Rust code **natively on your host machine**, you must set/export these host overrides before running `cargo`:

- for unix based machine
```bash
export POSTGRES_HOST=localhost
export MONGO_HOST=localhost
export REDIS_HOST=localhost
export MINIO_HOST=localhost
export ELASTICSEARCH_HOST=localhost
export SMTP_HOST=localhost
export SPAMC_HOST=localhost
```

- for windows
```bash
set POSTGRES_HOST=localhost
set MONGO_HOST=localhost
set REDIS_HOST=localhost
set MINIO_HOST=localhost
set ELASTICSEARCH_HOST=localhost
set SMTP_HOST=localhost
set SPAMC_HOST=localhost
```


## 2. Bootstrapping Local Infrastructure

Rather than installing dependencies (MongoDB, PostgreSQL, Redis, MinIO, Postfix, SpamAssassin, Elasticsearch) natively, RCMail relies on `docker-compose`.

From the project root, launch the required services in background mode:

```bash
docker compose up -d postgres mongodb redis minio postfix spamassassin elasticsearch
```

Verify that the services are healthy:

```bash
docker compose ps
```

*Note: You may encounter network port conflicts if you already have local Postgres or Redis running on ports `5432` or `6379`. Stop conflicting services or modify the `.env` configuration ports before booting Docker Compose.*

## 3. Starting the Backend Systems

The backend is composed of two primary binaries: the `api` node and the `worker` node. The `api` node manages user interactions via HTTP, while the `worker` manages jobs off the Redis queue.

### Run Database Migrations

You don't need to manually invoke SQL scripts. The `sqlx` migration library inside Rust automatically migrates the latest schema changes on boot. 

### Booting the HTTP API

```bash
cd backend
cargo run --bin api
```

The server will output: `Starting server on 0.0.0.0:8080`. You can now point API clients, like Postman, curl, or frontend local development servers, at `http://localhost:8080`.

### Booting the Worker
You must run the worker in a second terminal to process background jobs (specifically: sending an email, or processing inbound emails from SpamAssassin).

```bash
cd backend
cargo run --bin worker
```

## 4. Starting the Frontend Web Client

RCMail includes a Next.js 16 frontend application located in the `frontend` directory.

1. Initialize the environment:
```bash
cd frontend
cp .env.example .env
```
2. Install dependencies and start the development server:
```bash
npm install
npm run dev
```

The frontend will be available at `http://localhost:3000` and proxy requests to your Rust backend.

## 5. Running the Test Suite

RCMail runs heavily automated unit, integration, and architecture mock tests.

To verify that your installation is fully functional, run the verification scripts. Note that many tests rely on isolated, rolled-back connections to the local PostgreSQL instance. Make sure you export the Database URL context.

```bash
export DATABASE_URL='postgres://rcmail:rcmail@localhost:5432/rcmail'
cd backend
cargo test --workspace -- --test-threads=1
```

*Note on `--test-threads=1`: Due to `sqlx::test` provisioning schemas dynamically against the same Docker Postgres instance, concurrent multi-threaded execution can randomly crash missing table drops. Run tests synchronously.*

## 6. Development Utilities

- **Scripts**: A pre-bundled `smoke.sh` script is available to run all checks seamlessly.
```bash
./scripts/smoke.sh
```

- **MinIO Dashboard**: Navigate to `http://localhost:9001` to view your local uploaded Object Storage buckets via the GUI (Credentials typically default to `minioadmin` for local execution unless overridden natively).

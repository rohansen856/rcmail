#!/usr/bin/env sh

set -eu

SKIP_POSTGRES_UP=0

while [ "$#" -gt 0 ]; do
    case "$1" in
        --skip-postgres-up)
            SKIP_POSTGRES_UP=1
            ;;
        *)
            echo "unknown argument: $1" >&2
            exit 1
            ;;
    esac
    shift
done

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
ROOT_DIR=$(CDPATH= cd -- "$SCRIPT_DIR/.." && pwd)

echo "Checking compose configuration..."
cd "$ROOT_DIR"
docker compose config >/dev/null

if [ "$SKIP_POSTGRES_UP" -ne 1 ]; then
    echo "Starting local Postgres from Compose..."
    docker compose up -d postgres >/dev/null
fi

echo "Running backend workspace tests..."
cd "$ROOT_DIR/backend"
DATABASE_URL='postgres://rcmail:rcmail@localhost:5432/rcmail' cargo test --workspace

echo "Verification checks passed."

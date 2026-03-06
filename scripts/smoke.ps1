param(
    [switch]$SkipPostgresUp
)

$ErrorActionPreference = "Stop"

Write-Host "Checking compose configuration..."
docker compose config | Out-Null

if (-not $SkipPostgresUp) {
    Write-Host "Starting local Postgres from Compose..."
    docker compose up -d postgres | Out-Null
}

Write-Host "Running backend workspace tests..."
Push-Location "backend"
try {
    $env:DATABASE_URL = "postgres://rcmail:rcmail@localhost:5432/rcmail"
    cargo test --workspace
}
finally {
    Remove-Item Env:DATABASE_URL -ErrorAction SilentlyContinue
    Pop-Location
}

Write-Host "Verification checks passed."

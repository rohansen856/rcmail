param(
    [switch]$SkipUp
)

$ErrorActionPreference = "Stop"

if (-not $SkipUp) {
    docker compose up -d postgres mongodb redis minio elasticsearch postfix spamassassin api worker nginx
}

Write-Host "Checking compose configuration..."
docker compose config | Out-Null

Write-Host "Checking service list..."
docker compose ps

Write-Host "Checking API health..."
$health = Invoke-WebRequest -UseBasicParsing -Uri "http://localhost:8088/health"
if ($health.StatusCode -ne 200) {
    throw "Expected API health endpoint to return 200."
}

Write-Host "Smoke checks passed."


# Infrastructure Notes

This directory is reserved for environment-specific infrastructure assets that should stay separate from application code.

Current baseline:

- environment values live in `.env` derived from `.env.example`
- Docker Compose is the source of truth for local service topology
- service-specific configs live in `docker/`

Later additions can include:

- staging overrides
- deployment manifests
- DNS and deliverability runbooks after public delivery is in scope


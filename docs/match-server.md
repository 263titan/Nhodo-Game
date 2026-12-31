# Nhodo Match Server

The match server is a minimal authenticated HTTP adapter around the authoritative Rust game engine.

The complete operational guide, including endpoints, local setup, authentication configuration and deployment limitations, is maintained alongside the service:

[Open the match-server README](https://github.com/263titan/Nhodo-Game/blob/main/services/nhodo-match-server/README.md).

The service is currently single-process and in-memory. It is not production-ready and must not be exposed directly to the public internet.

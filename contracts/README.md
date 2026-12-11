# Contracts

OpenAPI and realtime schema are shared, versioned sources of truth. The backend exports the OpenAPI contract. Windows and Linux share Rust consumers and Android uses Kotlin consumers. HTTP and realtime behavioral tests keep these consumers aligned with the shared contracts. Additive changes are preferred; breaking changes require a new API/event version and coordinated migration.

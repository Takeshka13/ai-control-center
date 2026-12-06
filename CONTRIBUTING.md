# Contributing

Use Windows x64 with the MSVC Rust toolchain, Node.js and WebView2. Fork or branch from the current revision, keep changes focused, and preserve English and Russian UI text. Describe user-visible behavior and list the checks you ran.

```powershell
npm ci
npm run lint
npm test
npm run build
cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check
cargo check --manifest-path src-tauri/Cargo.toml --locked
cargo clippy --manifest-path src-tauri/Cargo.toml --locked --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml --locked
```

Use disposable projects and synthetic contents when testing TimeMachine restore or rollback. Keep credentials, user data, screenshots with identifying content, built installers, and local audit files out of submissions. Follow the private reporting guidance for security issues. [Security policy](SECURITY.md)

# AI Control Center

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="branding/acc-logo-on-light.svg">
  <img src="branding/acc-logo.png" alt="AI Control Center" height="112">
</picture>

**PowerToys for the AI Era.**

[Русский](README.ru.md)

A Windows-first desktop control center for AI models, agents and system resources. The English/Russian shell has collapsible navigation, a Dashboard with live system readings and 60-second CPU and RAM charts, and a Settings page. Language, theme and refresh interval are saved locally.

AI Task Manager passively detects local tools and reads supported Codex session metadata. It distinguishes running processes from recorded task activity and shows available token usage, quota windows, and agent relationships. [Provider adapters](docs/PROVIDER_ADAPTERS.md)

AI Connect pairs a phone over the local network for read-only monitoring of PC metrics and observed AI activity. The experimental HTTP server is off until you choose an interface and accept the unencrypted transport. [Android setup and security](docs/AI_CONNECT.md)

AI TimeMachine keeps local checkpoints for Windows projects with or without Git. Compare files or preview a restore with an automatic safety checkpoint. [Protection scope and recovery](docs/AI_TIMEMACHINE.md)

## Install on Windows

The v0.1.0 release candidate targets Windows 10 and 11 x64. Use the NSIS installer for normal installation, the MSI for Windows Installer workflows, or the standalone EXE on a PC with WebView2 Runtime. Release binaries use embedded assets. [Installation, signing and known limitations](docs/INSTALLATION.md)

The Dashboard, AI Task Manager, AI Connect, AI TimeMachine and Settings are available. Scheduling, agent inventories, recovery notifications and remote actions are planned. [Roadmap](docs/ROADMAP.md)

## Develop on Windows

Install Node.js 22.13+ (22.x, 24.x or 26.x), the stable Rust MSVC toolchain with `rustfmt` and `clippy`, the Visual Studio C++ x64 toolchain, Windows SDK and WebView2 Runtime. Reopen your terminal after installing Rust so it sees Cargo on `PATH`.

```powershell
npm ci
npm run tauri dev
```

In VS Code, install the workspace’s recommended extensions and select **AI Control Center — Rust** in **Run and Debug**. F5 starts Vite, builds the Rust binary and opens the app in CodeLLDB. After debugging, use **Tasks: Terminate Task** to stop **Vite: start** before running the Tauri CLI in another terminal. Use WebView DevTools in debug builds to inspect the React UI.

## Checks

```powershell
npm run typecheck
npm run lint
npm test
npm run build
cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check
cargo check --manifest-path src-tauri/Cargo.toml --locked
cargo clippy --manifest-path src-tauri/Cargo.toml --locked --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml --locked
npm run tauri info
```

- [Architecture](docs/ARCHITECTURE.md)
- [Changelog](CHANGELOG.md)
- [Contributing](CONTRIBUTING.md)
- [Security](SECURITY.md)
- [AI team and model checks](docs/AI_TEAM.md)
- [Contributor and agent instructions](AGENTS.md)
- [MIT license](LICENSE)
- [Inter font license](public/licenses/Inter-OFL.txt)

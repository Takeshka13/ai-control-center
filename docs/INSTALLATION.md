# Installation

The v0.1.0 candidate is built for Windows 10 and 11 x64. Rust, Node.js, Visual Studio and Vite are development tools. End users need Windows and Microsoft Edge WebView2 Runtime.

- Use the **NSIS setup EXE** for a normal current-user installation.
- Use the **MSI** for a Windows Installer workflow and follow its permission prompts.
- Run **ai-control-center.exe** directly on a PC with WebView2 Runtime. It uses the same per-user application data as the installed app.

The installers are configured to download Microsoft's WebView2 bootstrapper if the runtime is missing. This requires internet access. On an offline PC, install WebView2 Evergreen Standalone from an approved Microsoft download separately. An unsigned candidate can trigger Windows reputation warnings. Verify the source and SHA-256 checksum before running it. [Tauri Windows installer options](https://v2.tauri.app/distribute/windows-installer/) · [Microsoft WebView2](https://developer.microsoft.com/microsoft-edge/webview2/)

The standalone release checks WebView2 before opening the main window and displays installation guidance if the runtime is unavailable.

The approved source artwork lives in `branding/`. Tauri uses `acc-icon.ico` for the Windows executable, window, NSIS installer and the MSI product and shortcut icon. The MSI wizard also uses a banner sized from the approved icon. The mobile browser and PWA use the generated sizes under `mobile/public/`. Set real Windows signing credentials in the release environment when available.

Maintainers can build both installers locally with `npm run tauri build -- --target x86_64-pc-windows-msvc --bundles nsis,msi`. The output is under `src-tauri/target/x86_64-pc-windows-msvc/release` and its `bundle` directory.

## Установка на Windows

Для Windows 10 и 11 x64 запустите NSIS-установщик или MSI. Отдельный `ai-control-center.exe` можно запустить на компьютере с WebView2 Runtime. Rust, Node.js и средства сборки для работы приложения не нужны.

Если WebView2 отсутствует, установщику нужен интернет для загрузки компонента Microsoft. На компьютере без сети заранее установите официальный пакет WebView2 Evergreen Standalone. Текущая сборка не подписана. Проверяйте источник и SHA‑256 файла перед запуском. [Microsoft WebView2](https://developer.microsoft.com/microsoft-edge/webview2/)

Отдельный EXE проверяет WebView2 до открытия главного окна и показывает подсказку, если компонент недоступен.

## Подключение телефона

1. Подключите телефон и компьютер к одной доверенной Wi‑Fi сети.
2. Откройте **AI Connect**, выберите IPv4-интерфейс Wi‑Fi и подтвердите условия экспериментального HTTP. Запустите сервер.
3. Нажмите **«Подключить устройство»**, отсканируйте QR-код камерой телефона и откройте ссылку в браузере.
4. Запросите сопряжение. Сверьте шестизначный номер на обоих устройствах и подтвердите запрос на ПК.
5. Для завершения доступа отзовите сессию или остановите сервер. [Диагностика подключения](AI_CONNECT.md)

## Known limitations

- The Windows x64 candidate is the first target. ARM64, Linux and macOS packages are outside this release.
- AI Connect is read-only. LAN HTTP is unencrypted and a regular HTTP LAN origin generally cannot install the PWA.
- AI Task Manager depends on evidence from passive local logs and processes. Some models, tokens, limits and agent events may be unavailable.
- TimeMachine snapshots exclude known credential paths and cannot identify every secret in source files. A multi-file restore can partially fail. Auto snapshots from Codex are best-effort and can arrive after editing starts.
- GPU metrics depend on available Windows counters and drivers. Unsupported readings are shown as unavailable.

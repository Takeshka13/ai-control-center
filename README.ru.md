<div align="center">

<img src="docs/media/github-banner.png" alt="AI Control Center" width="100%">

# AI Control Center

**PowerToys for the AI Era.**

Следи за ИИ-агентами. Подключай телефон. Защищай свои проекты.

[![Release](https://img.shields.io/github/v/release/Takeshka13/ai-control-center?include_prereleases&style=for-the-badge&color=C200FB)](https://github.com/Takeshka13/ai-control-center/releases)
[![License](https://img.shields.io/badge/License-MIT-C200FB?style=for-the-badge)](LICENSE)
[![Platform](https://img.shields.io/badge/Windows-x64-303034?style=for-the-badge&logo=windows)](docs/INSTALLATION.md)
[![Stars](https://img.shields.io/github/stars/Takeshka13/ai-control-center?style=for-the-badge&color=C200FB)](https://github.com/Takeshka13/ai-control-center/stargazers)

[![Download](https://img.shields.io/badge/Download_for_Windows-C200FB?style=for-the-badge)](https://github.com/Takeshka13/ai-control-center/releases)

[English](README.md) · [Русский](README.ru.md) · [Документация](docs/ARCHITECTURE.md) · [Сообщить об ошибке](https://github.com/Takeshka13/ai-control-center/issues)

</div>

---

## Весь рабочий процесс с ИИ — в одном приложении

AI Control Center — бесплатное приложение с открытым исходным кодом для мониторинга ИИ-инструментов, системных ресурсов и защиты локальных проектов.

Для работы самого AI Control Center не требуется обязательная регистрация или облачный сервис. Мониторинг и снимки выполняются локально. Поддерживаемые ИИ-инструменты могут требовать собственные учётные записи.

## Возможности

| Модуль | Назначение | Статус |
|---|---|---|
| Dashboard | Мониторинг CPU, RAM, GPU и видеопамяти | Доступен |
| AI Task Manager | Сессии Codex, токены, квоты и агенты | Доступен |
| AI Connect | Мониторинг с телефона через локальную сеть | Доступен |
| AI TimeMachine | Контрольные точки, сравнение и восстановление файлов | Доступен |
| AI Themes | 14 вариантов оформления | Доступен |
| AI Scheduler | Очередь заданий и расписание | В разработке |
| AI Passport | Общий контекст и переносимая память | Запланирован |
| AI Doctor | Диагностика ИИ-инструментов | Запланирован |
| AI Guild | Рабочее пространство команды агентов | Запланирован |
| AI Game Mode | Управление системными ресурсами | Запланирован |
| AI Capture | Передача экранного контекста ИИ | Запланирован |
| AI Extensions | Расширения сообщества | Запланирован |

## Скриншоты

### Dashboard — системный мониторинг в реальном времени

[![Главный экран AI Control Center](docs/media/01-dashboard.png)](docs/media/01-dashboard.png)

| AI Task Manager | AI Connect |
|:---:|:---:|
| [![AI Task Manager](docs/media/02-task-manager.png)](docs/media/02-task-manager.png) | [![AI Connect](docs/media/03-ai-connect.png)](docs/media/03-ai-connect.png) |
| Мониторинг ИИ-инструментов и сессий | Настройка подключения телефона |

| AI TimeMachine | Оформление |
|:---:|:---:|
| [![AI TimeMachine](docs/media/04-time-machine.png)](docs/media/04-time-machine.png) | [![Коллекция тем](docs/media/05-themes.png)](docs/media/05-themes.png) |
| Настройка контрольных точек проекта | 14 вариантов оформления |

*Реальные скриншоты Windows-версии v0.1.0. Нажмите на изображение, чтобы открыть его в полном размере.*

## Dashboard

Системные показатели в реальном времени, графики загрузки CPU и RAM за последнюю минуту, сведения об оборудовании и дисках, настраиваемый интервал обновления. Доступность метрик зависит от оборудования.

## AI Task Manager

Обнаружение установленных и работающих ИИ-инструментов. Мониторинг поддерживаемых сессий Codex, наблюдаемой активности, доступных данных о токенах, квотах и связях агентов. Пассивный мониторинг не требует дополнительных запросов к моделям.

[Поддерживаемые адаптеры и ограничения](docs/PROVIDER_ADAPTERS.md)

## AI Connect

Подключи смартфон через QR-код и наблюдай за системными показателями, ИИ-инструментами и доступной статистикой в браузере телефона. Поддерживаются полноэкранный режим, переподключение, независимое оформление и отзыв доступа.

> Экспериментальный режим AI Connect использует незашифрованный HTTP в локальной сети. Сервер выключен по умолчанию. Доступен только мониторинг. Используйте доверенную сеть.

[Подключение и безопасность](docs/AI_CONNECT.md)

## AI TimeMachine

Создавай локальные контрольные точки проектов с Git и без Git. Сравнивай файлы, просматривай различия и восстанавливай выбранные файлы или защищаемую область проекта. Перед восстановлением создаётся защитный снимок. Повторяющееся содержимое дедуплицируется по SHA-256.

Автоматический снимок, созданный при обнаружении активности агента, не гарантирует сохранение состояния до первой правки. Для точной исходной точки создавайте ручной снимок перед запуском агента.

[Область защиты и восстановление](docs/AI_TIMEMACHINE.md)

## Оформление

14 вариантов оформления: Original, Light, Electric Night, Burgundy, Cyberpunk, Deep Ocean, Emerald, Inferno, Midnight Blue, Sakura, Arctic, Matcha, Porcelain и System.

Русский и английский языки, сворачиваемая навигация и локальное сохранение настроек.

## Производительность

| CPU в фоне | Частная резидентная RAM | Установщик NSIS |
|:---:|:---:|:---:|
| **~0,31%** | **~122 МБ** | **4,77 МБ** |

Показатели предыдущего кандидата на релиз измерены на AMD Ryzen 5 4500U с 16 ГБ оперативной памяти за 45 секунд на режим, включая процессы WebView2. Суммарный рабочий набор памяти в свёрнутом режиме составлял около 421 МБ и может включать общие страницы памяти. Создание снимков и сравнение файлов требуют дополнительных ресурсов. Долгосрочные замеры ещё не выполнены.

## Установка

Windows 10 / 11 x64. Требуется Microsoft Edge WebView2 Runtime.

Загрузите предварительную версию на странице [Releases](https://github.com/Takeshka13/ai-control-center/releases).

| Пакет | Назначение |
|---|---|
| Setup EXE | Рекомендуемый установщик |
| MSI | Пакет Windows Installer |
| Standalone EXE | Запуск без установки при наличии WebView2 |

Исполняемые файлы пока не имеют цифровой подписи. Полный цикл установки и удаления на чистой Windows ещё предстоит проверить.

[Инструкция и известные ограничения](docs/INSTALLATION.md#установка-на-windows) · [Контрольные суммы SHA-256](docs/RELEASE_v0.1.0.md)

## Технологии и разработка

Rust, Tauri 2, React, TypeScript, SQLite, Vite.

Подробные требования, команды запуска и проверки находятся в [англоязычном README](README.md#development). Кандидат v0.1.0 прошёл 63 автоматических теста.

## Документация

[Архитектура](docs/ARCHITECTURE.md) · [Дорожная карта](docs/ROADMAP.md) · [Изменения](CHANGELOG.md) · [Участие в разработке](CONTRIBUTING.md) · [Безопасность](SECURITY.md) · [Лицензия MIT](LICENSE) · [Лицензия шрифта Inter](public/licenses/Inter-OFL.txt)

---

<div align="center">

<img src="branding/acc-icon.png" width="72" alt="AI Control Center">

**PowerToys for the AI Era.**

Если AI Control Center оказался полезен, поставь звезду проекту на GitHub.

[![Star on GitHub](https://img.shields.io/badge/Star_on_GitHub-C200FB?style=for-the-badge&logo=github&logoColor=white)](https://github.com/Takeshka13/ai-control-center)

</div>

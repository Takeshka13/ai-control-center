export const messages = {
  en: {
    dashboard: "Dashboard",
    language: "Interface language",
    ready: "Desktop connected",
    connecting: "Connecting",
    unavailable: "Desktop unavailable",
    applicationState: "Application state",
    applicationStateDescription:
      "Local state shared between the desktop interface and the Rust backend.",
    eventSchema: "Event schema",
    revision: "State revision",
    interface: "Interface",
    languageName: "English",
    connectDescription:
      "Pair a phone over your local network to monitor agents, resources and limits.",
    connectStatus: "Pairing is planned",
    localeError: "The interface language could not be changed. Try again.",
    connectionError: "The desktop interface could not connect to its backend.",
  },
  ru: {
    dashboard: "Обзор",
    language: "Язык интерфейса",
    ready: "Рабочий стол подключён",
    connecting: "Подключение",
    unavailable: "Рабочий стол недоступен",
    applicationState: "Состояние приложения",
    applicationStateDescription:
      "Локальное состояние, общее для интерфейса и серверной части на Rust.",
    eventSchema: "Схема событий",
    revision: "Версия состояния",
    interface: "Интерфейс",
    languageName: "Русский",
    connectDescription:
      "Подключите смартфон по локальной сети для мониторинга агентов, ресурсов и лимитов.",
    connectStatus: "Подключение запланировано",
    localeError: "Не удалось изменить язык интерфейса. Повторите попытку.",
    connectionError:
      "Интерфейсу не удалось подключиться к серверной части приложения.",
  },
} as const;

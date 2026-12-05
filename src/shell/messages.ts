const moduleNames = {
  "task-manager": "AI Task Manager",
  "time-machine": "AI TimeMachine",
  scheduler: "AI Scheduler",
  passport: "AI Passport",
  doctor: "AI Doctor",
  guild: "AI Guild",
  "game-mode": "AI Game Mode",
  capture: "AI Capture",
  connect: "AI Connect",
  extensions: "AI Extensions",
} as const;

export const shellMessages = {
  en: {
    sections: { ...moduleNames, dashboard: "Dashboard", settings: "Settings" },
    navigation: "Main navigation",
    workspace: "Workspace",
    expand: "Expand sidebar",
    collapse: "Collapse sidebar",
    skip: "Skip to content",
    version: "Application version",
    developing: "In development",
    developingDetail: "This module will be available in a future release.",
  },
  ru: {
    sections: { ...moduleNames, dashboard: "Обзор", settings: "Настройки" },
    navigation: "Основная навигация",
    workspace: "Рабочая область",
    expand: "Развернуть боковое меню",
    collapse: "Свернуть боковое меню",
    skip: "Перейти к содержимому",
    version: "Версия приложения",
    developing: "В разработке",
    developingDetail: "Модуль станет доступен в одном из следующих выпусков.",
  },
} as const;

export const noticeLabels = {
  en: {
    started: "Task started", completed: "Task completed", failed: "Task failed",
    cancelled: "Task cancelled", timedOut: "Task timed out", confirmation: "Confirmation required",
    quotaBlocked: "Waiting for Codex quota", quotaResetSoon: "Observed quota reset approaching",
    quotaAvailable: "Codex quota available", checkpoint: "Checkpoint created",
    checkpointFailed: "Checkpoint failed", phoneConnected: "Phone connected",
    deviceRevoked: "Device access revoked", systemError: "System error",
    agentFinished: "Observed agent task completed", agentFailed: "Observed agent task failed",
  },
  ru: {
    started: "Задание начато", completed: "Задание завершено", failed: "Ошибка задания",
    cancelled: "Задание отменено", timedOut: "Истёк таймаут задания", confirmation: "Требуется подтверждение",
    quotaBlocked: "Ожидание лимита Codex", quotaResetSoon: "Приближается наблюдаемое время сброса квоты",
    quotaAvailable: "Квота Codex доступна", checkpoint: "Контрольная точка создана",
    checkpointFailed: "Ошибка контрольной точки", phoneConnected: "Телефон подключён",
    deviceRevoked: "Доступ устройства отозван", systemError: "Системная ошибка",
    agentFinished: "Наблюдаемое задание агента завершено", agentFailed: "Ошибка наблюдаемого задания агента",
  },
};
export type NoticeKind = keyof typeof noticeLabels.en;

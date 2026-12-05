import { Check, Languages, Timer } from "lucide-react";
import { Panel } from "@/components/ui/panel";
import { messages } from "@/modules/dashboard/messages";
import { intervals, isInterval } from "@/state/snapshot";
import { resolveTheme, themeIds, themeLabel } from "@/themes/registry";
import type { useApplication } from "@/state/use-application";

export function Settings({
  application,
}: {
  application: ReturnType<typeof useApplication>;
}) {
  const {
    snapshot,
    connectionError,
    settingsError,
    pending,
    systemLight,
    locale,
    changeLocale,
    changeTheme,
    changeInterval,
  } = application;
  const copy = messages[locale];
  const disabled = !snapshot?.settingsWritable || pending;
  const notice = connectionError
    ? copy.connectionError
    : settingsError
      ? copy.settingsError
      : snapshot?.settingsWritable === false
        ? copy.readOnlySettings
        : null;

  return (
    <div className="settings-page">
      {notice && (
        <p className="settings-notice" role="alert">
          {notice}
        </p>
      )}
      <Panel className="settings-panel" aria-label={copy.preferences}>
        <label className="setting">
          <span className="setting-icon">
            <Languages size={18} aria-hidden="true" />
          </span>
          <span className="setting-copy">
            <strong>{copy.language}</strong>
          </span>
          <select
            value={locale}
            disabled={disabled}
            onChange={({ currentTarget: { value } }) => {
              if (value === "en" || value === "ru") void changeLocale(value);
            }}
          >
            <option value="en" lang="en">
              English
            </option>
            <option value="ru" lang="ru">
              Русский
            </option>
          </select>
        </label>
        <label className="setting">
          <span className="setting-icon">
            <Timer size={18} aria-hidden="true" />
          </span>
          <span className="setting-copy">
            <strong>{copy.refreshInterval}</strong>
            <small>{copy.intervalHint}</small>
          </span>
          <select
            value={snapshot?.intervalSeconds ?? 2}
            disabled={disabled}
            onChange={({ currentTarget: { value } }) => {
              const seconds = Number(value);
              if (isInterval(seconds)) void changeInterval(seconds);
            }}
          >
            {intervals.map((seconds) => (
              <option key={seconds} value={seconds}>
                {seconds} {copy.seconds}
              </option>
            ))}
          </select>
        </label>
      </Panel>
      <Panel className="theme-collection" aria-labelledby="appearance-heading">
        <h2 id="appearance-heading" className="panel-title">
          {copy.theme}
        </h2>
        <p className="panel-note">{copy.themeHint}</p>
        <div className="theme-grid">
          {themeIds.map((theme) => {
            const selected = (snapshot?.theme ?? "dark") === theme;
            return (
              <button
                type="button"
                key={theme}
                className="theme-card"
                aria-pressed={selected}
                disabled={disabled}
                onClick={() => {
                  if (!selected) void changeTheme(theme);
                }}
              >
                <span
                  className="theme-preview"
                  data-theme={resolveTheme(theme, systemLight)}
                  aria-hidden="true"
                >
                  <span className="theme-preview-rail" />
                  <span className="theme-preview-content">
                    <i />
                    <i />
                    <i />
                  </span>
                  <span className="theme-swatches">
                    <i />
                    <i />
                    <i />
                  </span>
                </span>
                <span className="theme-card-caption">
                  {themeLabel(theme, locale)}
                  {selected && <Check size={15} aria-hidden="true" />}
                </span>
              </button>
            );
          })}
        </div>
      </Panel>
    </div>
  );
}

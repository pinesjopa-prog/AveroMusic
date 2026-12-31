import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  Check,
  Download,
  Palette,
  Layers,
  SlidersHorizontal,
  Plug,
  RotateCcw,
  LogIn,
  LogOut,
  Upload,
} from "lucide-react";
import { useSettingsStore } from "../store/useSettingsStore";
import { useMusicStore } from "../store/useMusicStore";
import type { ProviderInfo } from "../types/provider";
import type {
  AudioQuality,
  BackgroundPattern,
  BorderRadius,
  Density,
  FontFamily,
  ThemeId,
} from "../types/settings";

type TabId = "appearance" | "providers" | "audio" | "integrations";

const TABS: { id: TabId; label: string; icon: typeof Palette }[] = [
  { id: "appearance", label: "Внешний вид", icon: Palette },
  { id: "providers", label: "Площадки и контент", icon: Layers },
  { id: "audio", label: "Звук и EQ", icon: SlidersHorizontal },
  { id: "integrations", label: "Интеграции", icon: Plug },
];

const THEMES: { id: ThemeId; label: string; swatch: string }[] = [
  { id: "apple-dark", label: "Apple Dark", swatch: "#111113" },
  { id: "obsidian", label: "Obsidian", swatch: "#080809" },
  { id: "slate-light", label: "Slate Light", swatch: "#f4f4f6" },
  { id: "winter-night", label: "Зимняя ночь ❄", swatch: "#0b1118" },
];

const ACCENTS = [
  "#fa2d48",
  "#3b82f6",
  "#10b981",
  "#f59e0b",
  "#8b5cf6",
  "#ec4899",
];

const PATTERNS: { id: BackgroundPattern; label: string }[] = [
  { id: "none", label: "Без узора" },
  { id: "dots", label: "Точки" },
  { id: "grid", label: "Сетка" },
  { id: "diagonal", label: "Диагональ" },
  { id: "noise", label: "Зерно" },
];

const FONTS: { id: FontFamily; label: string }[] = [
  { id: "system", label: "Системный" },
  { id: "inter", label: "Inter" },
  { id: "segoe", label: "Segoe UI" },
  { id: "mono", label: "Моно" },
];

const DENSITIES: { id: Density; label: string }[] = [
  { id: "compact", label: "Компактный" },
  { id: "comfortable", label: "Обычный" },
];

const RADII: { id: BorderRadius; label: string }[] = [
  { id: "sharp", label: "Строгие" },
  { id: "medium", label: "Средние" },
  { id: "rounded", label: "Мягкие" },
];

const QUALITIES: { id: AudioQuality; label: string; desc: string }[] = [
  { id: "lossless", label: "Lossless FLAC", desc: "Максимальное качество" },
  { id: "high", label: "Высокое", desc: "До 320 кбит/с" },
  { id: "standard", label: "Стандартное", desc: "Экономия трафика" },
];

const EQ_LABELS = ["31", "62", "125", "250", "500", "1k", "2k", "4k", "8k", "16k"];

const EQ_PRESETS: { name: string; bands: number[] }[] = [
  { name: "Flat", bands: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0] },
  { name: "Bass Boost", bands: [6, 5, 4, 2, 0, 0, 0, 0, 1, 2] },
  { name: "Vocal", bands: [-2, -1, 0, 2, 4, 4, 3, 1, 0, -1] },
  { name: "Rock", bands: [4, 3, 2, 0, -1, 0, 2, 3, 4, 4] },
  { name: "Electronic", bands: [5, 4, 1, 0, -1, 1, 0, 2, 4, 5] },
  { name: "Acoustic", bands: [3, 2, 1, 1, 2, 1, 2, 3, 2, 1] },
  { name: "Late Night", bands: [2, 2, 1, 0, -1, -2, -1, 0, 1, 1] },
];

function Toggle({
  checked,
  onChange,
  label,
  description,
}: {
  checked: boolean;
  onChange: (value: boolean) => void;
  label: string;
  description?: string;
}) {
  return (
    <div className="flex items-center justify-between gap-4 py-2.5">
      <div className="min-w-0">
        <div className="text-[12.5px] font-medium">{label}</div>
        {description && (
          <div className="mt-0.5 text-[11px]" style={{ color: "var(--av-text-muted)" }}>
            {description}
          </div>
        )}
      </div>
      <button
        type="button"
        role="switch"
        aria-checked={checked}
        aria-label={label}
        onClick={() => onChange(!checked)}
        className="relative h-5 w-9 shrink-0 cursor-pointer rounded-full border transition-colors"
        style={{
          borderColor: checked ? "var(--av-accent)" : "var(--av-border-strong)",
          background: checked ? "var(--av-accent)" : "var(--av-active)",
        }}
      >
        <span
          className="absolute top-[1px] h-4 w-4 rounded-full bg-white shadow-sm transition-transform duration-150"
          style={{ left: checked ? "17px" : "1px" }}
        />
      </button>
    </div>
  );
}

export function SettingsView() {
  const { settings, patchSettings, resetSettings } = useSettingsStore();
  const {
    account,
    authBusy,
    authError,
    startOAuth,
    loginWithToken,
    logout,
    checkForUpdates,
  } = useMusicStore();
  const [tab, setTab] = useState<TabId>("appearance");
  const [providers, setProviders] = useState<ProviderInfo[]>([]);
  const [devices, setDevices] = useState<string[]>([]);
  const [cacheStats, setCacheStats] = useState<{
    count: number;
    sizeBytes: number;
    limitMb: number;
  } | null>(null);
  const [discordStatus, setDiscordStatus] = useState("");
  const [updateState, setUpdateState] = useState<{
    checking: boolean;
    error: string | null;
    info: {
      currentVersion: string;
      latestVersion: string;
      hasUpdate: boolean;
      releaseUrl: string;
      downloadUrl?: string | null;
    } | null;
  }>({ checking: false, error: null, info: null });
  const [themeNotice, setThemeNotice] = useState<string | null>(null);
  const [tokenInput, setTokenInput] = useState("");
  const [savedFlash, setSavedFlash] = useState(false);
  const importInputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    invoke<ProviderInfo[]>("list_providers")
      .then(setProviders)
      .catch(() => setProviders([]));
  }, [account]);

  useEffect(() => {
    if (tab === "audio") {
      invoke<string[]>("audio_list_devices")
        .then(setDevices)
        .catch(() => setDevices([]));
    }
    if (tab === "providers") {
      invoke<{ count: number; sizeBytes: number; limitMb: number }>(
        "cache_stats"
      )
        .then(setCacheStats)
        .catch(() => setCacheStats(null));
    }
    if (tab === "integrations") {
      invoke<string>("discord_get_status")
        .then(setDiscordStatus)
        .catch(() => setDiscordStatus(""));
    }
  }, [tab]);

  const applyPatch: typeof patchSettings = async (partial) => {
    await patchSettings(partial);
    setSavedFlash(true);
    window.setTimeout(() => setSavedFlash(false), 1400);
  };

  const { appearance, content, audio, integrations } = settings;

  const handleTokenLogin = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!tokenInput.trim()) return;
    await loginWithToken(tokenInput.trim());
    setTokenInput("");
  };

  return (
    <div className="flex h-full min-h-0 flex-col">
      {/* Header */}
      <div
        className="mb-4 flex items-center justify-between gap-4 border-b pb-3"
        style={{ borderColor: "var(--av-border)" }}
      >
        <div>
          <div className="flex items-center gap-2.5">
            <h1 className="text-[18px] font-semibold tracking-tight">
              Настройки
            </h1>
            {savedFlash && (
              <span
                className="inline-flex items-center gap-1 text-[11px] font-medium"
                style={{ color: "var(--av-success)" }}
                role="status"
              >
                <Check className="h-3 w-3" />
                Сохранено
              </span>
            )}
          </div>
          <p
            className="mt-0.5 text-[11.5px]"
            style={{ color: "var(--av-text-muted)" }}
          >
            Все изменения сохраняются автоматически и применяются сразу.
          </p>
        </div>
        <button type="button" onClick={resetSettings} className="av-btn">
          <RotateCcw className="h-3.5 w-3.5" />
          <span>Сбросить</span>
        </button>
      </div>

      {/* Inline tab bar */}
      <div
        className="mb-5 flex flex-wrap gap-1 border-b pb-2"
        style={{ borderColor: "var(--av-border)" }}
        role="tablist"
        aria-label="Разделы настроек"
      >
        {TABS.map(({ id, label, icon: Icon }) => {
          const active = tab === id;
          return (
            <button
              key={id}
              type="button"
              role="tab"
              aria-selected={active}
              onClick={() => setTab(id)}
              className={`av-nav-item flex items-center gap-1.5 px-3 py-1.5 text-[12px] ${
                active ? "av-nav-item-active" : ""
              }`}
            >
              <Icon
                className="h-3.5 w-3.5"
                style={{
                  color: active ? "var(--av-accent)" : "var(--av-text-muted)",
                }}
              />
              <span>{label}</span>
            </button>
          );
        })}
      </div>

      <div className="max-w-[640px] space-y-4 pb-6">
        {tab === "appearance" && (
          <>
            <div className="av-surface p-4">
              <div className="mb-2.5 text-[12px] font-medium">Тема</div>
              <div className="grid grid-cols-2 gap-2 sm:grid-cols-4">
                {THEMES.map((t) => {
                  const active = appearance.theme === t.id;
                  return (
                    <button
                      key={t.id}
                      type="button"
                      onClick={() => applyPatch({ appearance: { theme: t.id } })}
                      className="flex cursor-pointer items-center gap-2 border px-3 py-2 text-[12px] transition-colors hover:bg-[var(--av-hover)]"
                      style={{
                        borderRadius: "var(--av-radius)",
                        borderColor: active
                          ? "var(--av-accent)"
                          : "var(--av-border)",
                        background: active ? "var(--av-accent-soft)" : "transparent",
                      }}
                    >
                      <span
                        className="h-3.5 w-3.5 shrink-0 rounded-full border"
                        style={{
                          background: t.swatch,
                          borderColor: "var(--av-border-strong)",
                        }}
                      />
                      <span>{t.label}</span>
                    </button>
                  );
                })}
              </div>
              <div
                className="mt-2.5 border-t pt-1"
                style={{ borderColor: "var(--av-border)" }}
              >
                <Toggle
                  checked={appearance.snowfall}
                  onChange={(v) => applyPatch({ appearance: { snowfall: v } })}
                  label="Снег в интерфейсе ❄"
                  description="Лёгкий снегопад и новогодняя гирлянда в шапке окна."
                />
              </div>
            </div>

            <div className="av-surface p-4">
              <div className="mb-2.5 text-[12px] font-medium">Акцентный цвет</div>
              <div className="flex flex-wrap items-center gap-2">
                {ACCENTS.map((color) => {
                  const active =
                    appearance.accentColor.toLowerCase() === color.toLowerCase();
                  return (
                    <button
                      key={color}
                      type="button"
                      aria-label={`Акцентный цвет ${color}`}
                      onClick={() =>
                        applyPatch({ appearance: { accentColor: color } })
                      }
                      className="h-6 w-6 cursor-pointer rounded-sm border-2 transition-transform hover:scale-105"
                      style={{
                        background: color,
                        borderColor: active
                          ? "var(--av-text)"
                          : "transparent",
                      }}
                      title={color}
                    />
                  );
                })}
                <input
                  type="color"
                  aria-label="Свой акцентный цвет"
                  value={appearance.accentColor}
                  onChange={(e) =>
                    applyPatch({ appearance: { accentColor: e.target.value } })
                  }
                  className="ml-1 h-6 w-9 cursor-pointer border bg-transparent"
                  style={{
                    borderColor: "var(--av-border-strong)",
                    borderRadius: "var(--av-radius)",
                  }}
                />
              </div>
              <div
                className="mt-2.5 border-t pt-1"
                style={{ borderColor: "var(--av-border)" }}
              >
                <Toggle
                  checked={appearance.accentFromCover}
                  onChange={(v) =>
                    applyPatch({ appearance: { accentFromCover: v } })
                  }
                  label="Акцент из обложки трека"
                  description="Подстраивать цвет интерфейса под текущий альбом."
                />
              </div>
            </div>

            <div className="av-surface space-y-4 p-4">
              <div>
                <div className="mb-2 text-[12px] font-medium">Фоновый узор</div>
                <div className="flex flex-wrap gap-1.5">
                  {PATTERNS.map((p) => {
                    const active = appearance.backgroundPattern === p.id;
                    return (
                      <button
                        key={p.id}
                        type="button"
                        onClick={() =>
                          applyPatch({
                            appearance: { backgroundPattern: p.id },
                          })
                        }
                        className="cursor-pointer border px-2.5 py-1 text-[12px] transition-colors hover:bg-[var(--av-hover)]"
                        style={{
                          borderRadius: "var(--av-radius)",
                          borderColor: active
                            ? "var(--av-accent)"
                            : "var(--av-border)",
                          background: active
                            ? "var(--av-accent-soft)"
                            : "transparent",
                        }}
                      >
                        {p.label}
                      </button>
                    );
                  })}
                </div>
              </div>

              <div>
                <div className="mb-2 text-[12px] font-medium">Шрифт</div>
                <div className="flex flex-wrap gap-1.5">
                  {FONTS.map((f) => {
                    const active = appearance.fontFamily === f.id;
                    return (
                      <button
                        key={f.id}
                        type="button"
                        onClick={() =>
                          applyPatch({ appearance: { fontFamily: f.id } })
                        }
                        className="cursor-pointer border px-2.5 py-1 text-[12px] transition-colors hover:bg-[var(--av-hover)]"
                        style={{
                          borderRadius: "var(--av-radius)",
                          borderColor: active
                            ? "var(--av-accent)"
                            : "var(--av-border)",
                          background: active
                            ? "var(--av-accent-soft)"
                            : "transparent",
                        }}
                      >
                        {f.label}
                      </button>
                    );
                  })}
                </div>
              </div>

              <div className="grid grid-cols-2 gap-4">
                <div>
                  <div className="mb-2 text-[12px] font-medium">Плотность</div>
                  <div className="flex gap-1.5">
                    {DENSITIES.map((d) => {
                      const active = appearance.density === d.id;
                      return (
                        <button
                          key={d.id}
                          type="button"
                          onClick={() =>
                            applyPatch({ appearance: { density: d.id } })
                          }
                          className="flex-1 cursor-pointer border px-2 py-1 text-[12px] transition-colors hover:bg-[var(--av-hover)]"
                          style={{
                            borderRadius: "var(--av-radius)",
                            borderColor: active
                              ? "var(--av-accent)"
                              : "var(--av-border)",
                            background: active
                              ? "var(--av-accent-soft)"
                              : "transparent",
                          }}
                        >
                          {d.label}
                        </button>
                      );
                    })}
                  </div>
                </div>

                <div>
                  <div className="mb-2 text-[12px] font-medium">Скругления</div>
                  <div className="flex gap-1.5">
                    {RADII.map((r) => {
                      const active = appearance.borderRadius === r.id;
                      return (
                        <button
                          key={r.id}
                          type="button"
                          onClick={() =>
                            applyPatch({ appearance: { borderRadius: r.id } })
                          }
                          className="flex-1 cursor-pointer border px-2 py-1 text-[12px] transition-colors hover:bg-[var(--av-hover)]"
                          style={{
                            borderRadius: "var(--av-radius)",
                            borderColor: active
                              ? "var(--av-accent)"
                              : "var(--av-border)",
                            background: active
                              ? "var(--av-accent-soft)"
                              : "transparent",
                          }}
                        >
                          {r.label}
                        </button>
                      );
                    })}
                  </div>
                </div>
              </div>
            </div>

            <div className="av-surface space-y-3 p-4">
              <div className="text-[12px] font-medium">Масштаб интерфейса</div>
              <Toggle
                checked={appearance.autoScale}
                onChange={(v) =>
                  applyPatch({ appearance: { autoScale: v } })
                }
                label="Автомасштаб от размера окна"
                description="Плавно увеличивает интерфейс на больших экранах и при разворачивании окна."
              />
              <div
                className="border-t pt-3"
                style={{ borderColor: "var(--av-border)" }}
              >
                <div className="mb-2 flex items-center justify-between">
                  <span className="text-[12px] font-medium">
                    Ручной масштаб
                  </span>
                  <span
                    className="text-[12px] font-semibold tabular-nums"
                    style={{ color: "var(--av-accent)" }}
                  >
                    {Math.round((appearance.uiScale ?? 1.05) * 100)}%
                  </span>
                </div>
                <input
                  type="range"
                  aria-label="Масштаб интерфейса"
                  min={0.85}
                  max={1.5}
                  step={0.05}
                  value={appearance.uiScale ?? 1.05}
                  onChange={(e) =>
                    applyPatch({
                      appearance: { uiScale: Number(e.target.value) },
                    })
                  }
                  className="w-full cursor-pointer"
                  style={{ accentColor: "var(--av-accent)" }}
                />
                <div className="mt-2.5 flex flex-wrap gap-1.5">
                  {[0.9, 1.0, 1.15, 1.25, 1.4].map((preset) => {
                    const active =
                      Math.abs((appearance.uiScale ?? 1.05) - preset) < 0.01;
                    return (
                      <button
                        key={preset}
                        type="button"
                        onClick={() =>
                          applyPatch({ appearance: { uiScale: preset } })
                        }
                        className="cursor-pointer border px-2.5 py-1 text-[11.5px] tabular-nums transition-colors hover:bg-[var(--av-hover)]"
                        style={{
                          borderRadius: "var(--av-radius)",
                          borderColor: active
                            ? "var(--av-accent)"
                            : "var(--av-border)",
                          background: active
                            ? "var(--av-accent-soft)"
                            : "transparent",
                        }}
                      >
                        {Math.round(preset * 100)}%
                      </button>
                    );
                  })}
                </div>
                <p
                  className="mt-2 text-[11px]"
                  style={{ color: "var(--av-text-subtle)" }}
                >
                  Также работают Ctrl + / Ctrl - / Ctrl 0
                </p>
              </div>
            </div>

            <div className="av-surface space-y-2.5 p-4">
              <div className="text-[12px] font-medium">Разделы сайдбара</div>
              <p
                className="text-[11px]"
                style={{ color: "var(--av-text-muted)" }}
              >
                Нажмите на раздел, чтобы скрыть или показать его в боковой
                панели.
              </p>
              <div className="flex flex-wrap gap-1.5">
                {[
                  { id: "wave", label: "Моя волна" },
                  { id: "search", label: "Поиск" },
                  { id: "likes", label: "Любимые треки" },
                  { id: "playlists", label: "Плейлисты" },
                  { id: "albums", label: "Альбомы" },
                  { id: "artists", label: "Исполнители" },
                  { id: "downloads", label: "Загрузки" },
                ].map((item) => {
                  const hidden =
                    appearance.hiddenNavItems?.includes(item.id) ?? false;
                  return (
                    <button
                      key={item.id}
                      type="button"
                      onClick={() => {
                        const current = appearance.hiddenNavItems ?? [];
                        const next = hidden
                          ? current.filter((x) => x !== item.id)
                          : [...current, item.id];
                        applyPatch({ appearance: { hiddenNavItems: next } });
                      }}
                      className="cursor-pointer border px-2.5 py-1 text-[12px] transition-colors hover:bg-[var(--av-hover)]"
                      style={{
                        borderRadius: "var(--av-radius)",
                        borderColor: hidden
                          ? "var(--av-border)"
                          : "var(--av-accent)",
                        background: hidden
                          ? "transparent"
                          : "var(--av-accent-soft)",
                        color: hidden
                          ? "var(--av-text-subtle)"
                          : "var(--av-text)",
                        textDecoration: hidden ? "line-through" : "none",
                      }}
                    >
                      {item.label}
                    </button>
                  );
                })}
              </div>
            </div>

            <div className="av-surface space-y-2.5 p-4">
              <div className="text-[12px] font-medium">
                Экспорт и импорт темы (JSON)
              </div>
              <div className="flex flex-wrap gap-2">
                <button
                  type="button"
                  onClick={() => {
                    const payload = JSON.stringify(
                      { version: 1, appearance },
                      null,
                      2
                    );
                    const blob = new Blob([payload], {
                      type: "application/json",
                    });
                    const url = URL.createObjectURL(blob);
                    const a = document.createElement("a");
                    a.href = url;
                    a.download = "avero-theme.json";
                    a.click();
                    URL.revokeObjectURL(url);
                    setThemeNotice("Тема экспортирована в avero-theme.json");
                  }}
                  className="av-btn"
                >
                  <Download className="h-3.5 w-3.5" />
                  <span>Экспортировать JSON</span>
                </button>
                <button
                  type="button"
                  onClick={() => importInputRef.current?.click()}
                  className="av-btn"
                >
                  <Upload className="h-3.5 w-3.5" />
                  <span>Импортировать JSON</span>
                </button>
                <input
                  ref={importInputRef}
                  type="file"
                  accept=".json,application/json"
                  className="hidden"
                  onChange={async (e) => {
                    const file = e.target.files?.[0];
                    e.target.value = "";
                    if (!file) return;
                    try {
                      const text = await file.text();
                      const parsed = JSON.parse(text);
                      const next = parsed?.appearance ?? parsed;
                      if (!next || typeof next !== "object") {
                        setThemeNotice("Неверный формат файла темы");
                        return;
                      }
                      await applyPatch({ appearance: next });
                      setThemeNotice(`Тема «${file.name}» импортирована`);
                    } catch {
                      setThemeNotice("Не удалось прочитать JSON темы");
                    }
                  }}
                />
              </div>
              {themeNotice && (
                <div
                  className="text-[11px]"
                  style={{ color: "var(--av-text-muted)" }}
                >
                  {themeNotice}
                </div>
              )}
            </div>
          </>
        )}

        {tab === "providers" && (
          <>
            <div className="av-surface p-4">
              <div className="mb-3 flex items-center justify-between gap-4">
                <div className="min-w-0">
                  <div className="text-[13px] font-medium">Яндекс Музыка</div>
                  <div
                    className="mt-0.5 truncate text-[11px]"
                    style={{ color: "var(--av-text-muted)" }}
                  >
                    {account
                      ? `${account.displayName} (@${account.login})${
                          account.hasPlus ? " · Плюс активен" : ""
                        }`
                      : "Не подключено"}
                  </div>
                </div>
                {account ? (
                  <button type="button" onClick={logout} className="av-btn">
                    <LogOut className="h-3.5 w-3.5" />
                    <span>Выйти</span>
                  </button>
                ) : (
                  <button
                    type="button"
                    disabled={authBusy}
                    onClick={startOAuth}
                    className="av-btn-primary"
                  >
                    <LogIn className="h-3.5 w-3.5" />
                    <span>Войти через Яндекс</span>
                  </button>
                )}
              </div>

              {!account && (
                <form
                  onSubmit={handleTokenLogin}
                  className="mt-3 flex gap-2 border-t pt-3"
                  style={{ borderColor: "var(--av-border)" }}
                >
                  <input
                    type="password"
                    value={tokenInput}
                    onChange={(e) => setTokenInput(e.target.value)}
                    placeholder="Или вставьте OAuth-токен вручную..."
                    aria-label="OAuth-токен Яндекс Музыки"
                    className="av-input flex-1"
                  />
                  <button
                    type="submit"
                    disabled={authBusy || !tokenInput.trim()}
                    className="av-btn"
                  >
                    Войти
                  </button>
                </form>
              )}

              {authError && (
                <div
                  className="mt-2 text-[11.5px]"
                  style={{ color: "var(--av-danger)" }}
                  role="alert"
                >
                  {authError}
                </div>
              )}

              {providers.length > 0 && (
                <div
                  className="mt-3 flex flex-wrap items-center gap-1.5 border-t pt-3"
                  style={{ borderColor: "var(--av-border)" }}
                >
                  <span
                    className="mr-1 text-[11px]"
                    style={{ color: "var(--av-text-subtle)" }}
                  >
                    Возможности:
                  </span>
                  {["FLAC", "Моя волна", "Тексты", "Загрузки", "Лайки"].map(
                    (cap) => (
                      <span
                        key={cap}
                        className="border px-1.5 py-0.5 text-[10px]"
                        style={{
                          borderColor: "var(--av-border)",
                          borderRadius: "var(--av-radius)",
                          color: "var(--av-text-muted)",
                        }}
                      >
                        {cap}
                      </span>
                    )
                  )}
                </div>
              )}
            </div>

            <div className="av-surface px-4 py-1.5">
              <Toggle
                checked={content.hidePodcastsAndAudiobooks}
                onChange={(v) =>
                  applyPatch({ content: { hidePodcastsAndAudiobooks: v } })
                }
                label="Скрывать подкасты и аудиокниги"
                description="Вырезает их из поиска, медиатеки, альбомов и Моей волны."
              />
            </div>

            <div className="av-surface p-4">
              <div className="mb-2.5 text-[12px] font-medium">
                Качество аудио
              </div>
              <div className="space-y-1.5">
                {QUALITIES.map((q) => {
                  const active = content.audioQuality === q.id;
                  return (
                    <button
                      key={q.id}
                      type="button"
                      onClick={() =>
                        applyPatch({ content: { audioQuality: q.id } })
                      }
                      className="flex w-full cursor-pointer items-center justify-between border px-3 py-2 text-left transition-colors hover:bg-[var(--av-hover)]"
                      style={{
                        borderRadius: "var(--av-radius)",
                        borderColor: active
                          ? "var(--av-accent)"
                          : "var(--av-border)",
                        background: active
                          ? "var(--av-accent-soft)"
                          : "transparent",
                      }}
                    >
                      <span className="text-[12.5px] font-medium">{q.label}</span>
                      <span
                        className="text-[11px]"
                        style={{ color: "var(--av-text-muted)" }}
                      >
                        {q.desc}
                      </span>
                    </button>
                  );
                })}
              </div>
            </div>

            <div className="av-surface space-y-3 p-4">
              <div className="flex items-center justify-between gap-4">
                <div>
                  <div className="text-[12px] font-medium">Дисковый кеш</div>
                  <div
                    className="mt-0.5 text-[11px] tabular-nums"
                    style={{ color: "var(--av-text-muted)" }}
                  >
                    {cacheStats
                      ? `${cacheStats.count} треков · ${(
                          cacheStats.sizeBytes /
                          (1024 * 1024)
                        ).toFixed(1)} МБ из ${content.cacheLimitMb ?? 1024} МБ`
                      : "Автокеширование прослушанных треков (LRU)"}
                  </div>
                </div>
                <button
                  type="button"
                  onClick={async () => {
                    await invoke("cache_clear").catch(() => {});
                    const next = await invoke<{
                      count: number;
                      sizeBytes: number;
                      limitMb: number;
                    }>("cache_stats").catch(() => null);
                    setCacheStats(next);
                  }}
                  className="av-btn"
                >
                  Очистить кеш
                </button>
              </div>
              <div>
                <div className="mb-1.5 flex items-center justify-between text-[11.5px]">
                  <span style={{ color: "var(--av-text-muted)" }}>
                    Лимит кеша
                  </span>
                  <span className="tabular-nums font-medium">
                    {content.cacheLimitMb ?? 1024} МБ
                  </span>
                </div>
                <input
                  type="range"
                  aria-label="Лимит дискового кеша"
                  min={256}
                  max={8192}
                  step={256}
                  value={content.cacheLimitMb ?? 1024}
                  onChange={(e) =>
                    applyPatch({
                      content: { cacheLimitMb: Number(e.target.value) },
                    })
                  }
                  className="w-full cursor-pointer"
                  style={{ accentColor: "var(--av-accent)" }}
                />
              </div>
            </div>
          </>
        )}

        {tab === "audio" && (
          <div className="space-y-4">
            <div
              className="av-surface space-y-3 p-4"
              style={{ borderColor: "var(--av-border)" }}
            >
              <div>
                <div className="mb-1.5 text-[12px] font-medium">
                  Устройство вывода
                </div>
                <select
                  aria-label="Устройство вывода звука"
                  value={audio.outputDevice ?? ""}
                  onChange={(e) => {
                    const next = e.target.value || null;
                    applyPatch({ audio: { outputDevice: next } });
                    invoke("audio_set_device", { deviceName: next }).catch(
                      () => {}
                    );
                  }}
                  className="av-select w-full"
                >
                  <option value="">Системное по умолчанию</option>
                  {devices.map((name) => (
                    <option key={name} value={name}>
                      {name}
                    </option>
                  ))}
                </select>
              </div>

              <div
                className="divide-y border-t pt-1"
                style={{ borderColor: "var(--av-border)" }}
              >
                <Toggle
                  checked={audio.normalizeVolume}
                  onChange={(v) =>
                    applyPatch({ audio: { normalizeVolume: v } })
                  }
                  label="Нормализация громкости"
                  description="Выравнивать уровень громкости между треками."
                />
                <div className="flex items-center justify-between gap-4 py-2.5">
                  <div>
                    <div className="text-[12.5px] font-medium">Кроссфейд</div>
                    <div
                      className="mt-0.5 text-[11px] tabular-nums"
                      style={{ color: "var(--av-text-muted)" }}
                    >
                      {audio.crossfadeMs === 0
                        ? "Выключен"
                        : `${(audio.crossfadeMs / 1000).toFixed(1)} сек`}
                    </div>
                  </div>
                  <input
                    type="range"
                    aria-label="Длительность кроссфейда"
                    min={0}
                    max={10000}
                    step={500}
                    value={audio.crossfadeMs}
                    onChange={(e) =>
                      applyPatch({
                        audio: { crossfadeMs: Number(e.target.value) },
                      })
                    }
                    className="w-40 cursor-pointer"
                    style={{ accentColor: "var(--av-accent)" }}
                  />
                </div>
              </div>
            </div>

            {/* 10-band Equalizer */}
            <div className="av-surface space-y-4 p-4">
              <Toggle
                checked={audio.eqEnabled}
                onChange={(v) => {
                  applyPatch({ audio: { eqEnabled: v } });
                  invoke("audio_set_eq", {
                    enabled: v,
                    preampDb: audio.preampDb,
                    bands: audio.eqBands,
                  }).catch(() => {});
                }}
                label="10-полосный эквалайзер"
                description="Обработка звука в реальном времени (biquad peaking EQ)."
              />

              <div className="flex flex-wrap gap-1.5">
                {EQ_PRESETS.map((preset) => (
                  <button
                    key={preset.name}
                    type="button"
                    onClick={() => {
                      applyPatch({
                        audio: { eqEnabled: true, eqBands: preset.bands },
                      });
                      invoke("audio_set_eq", {
                        enabled: true,
                        preampDb: audio.preampDb,
                        bands: preset.bands,
                      }).catch(() => {});
                    }}
                    className="cursor-pointer border px-2.5 py-1 text-[11.5px] transition-colors hover:bg-[var(--av-hover)]"
                    style={{
                      borderColor: "var(--av-border)",
                      borderRadius: "var(--av-radius)",
                    }}
                  >
                    {preset.name}
                  </button>
                ))}
              </div>

              <div>
                <div className="mb-1.5 flex items-center justify-between text-[11.5px]">
                  <span style={{ color: "var(--av-text-muted)" }}>
                    Предусилитель (Preamp)
                  </span>
                  <span className="tabular-nums font-medium">
                    {audio.preampDb > 0 ? `+${audio.preampDb}` : audio.preampDb}{" "}
                    дБ
                  </span>
                </div>
                <input
                  type="range"
                  aria-label="Предусилитель эквалайзера"
                  min={-12}
                  max={12}
                  step={0.5}
                  value={audio.preampDb}
                  onChange={(e) => {
                    const preampDb = Number(e.target.value);
                    applyPatch({ audio: { preampDb } });
                    invoke("audio_set_eq", {
                      enabled: audio.eqEnabled,
                      preampDb,
                      bands: audio.eqBands,
                    }).catch(() => {});
                  }}
                  className="w-full cursor-pointer"
                  style={{ accentColor: "var(--av-accent)" }}
                />
              </div>

              <div className="grid grid-cols-10 gap-2 pt-2">
                {EQ_LABELS.map((label, idx) => {
                  const val = audio.eqBands[idx] ?? 0;
                  return (
                    <div
                      key={label}
                      className="flex flex-col items-center gap-2"
                    >
                      <span
                        className="text-[10px] tabular-nums"
                        style={{ color: "var(--av-text-muted)" }}
                      >
                        {val > 0 ? `+${val}` : val}
                      </span>
                      <div className="flex h-[120px] items-center justify-center">
                        <input
                          type="range"
                          aria-label={`Эквалайзер ${label} Гц`}
                          min={-12}
                          max={12}
                          step={0.5}
                          value={val}
                          onChange={(e) => {
                            const nextBands = [...audio.eqBands];
                            nextBands[idx] = Number(e.target.value);
                            applyPatch({ audio: { eqBands: nextBands } });
                            invoke("audio_set_eq", {
                              enabled: audio.eqEnabled,
                              preampDb: audio.preampDb,
                              bands: nextBands,
                            }).catch(() => {});
                          }}
                          className="h-1 w-[110px] -rotate-90 cursor-pointer"
                          style={{ accentColor: "var(--av-accent)" }}
                        />
                      </div>
                      <span
                        className="text-[10px] tabular-nums"
                        style={{ color: "var(--av-text-subtle)" }}
                      >
                        {label}
                      </span>
                    </div>
                  );
                })}
              </div>
            </div>
          </div>
        )}

        {tab === "integrations" && (
          <div className="space-y-4">
            <div
              className="av-surface divide-y px-4 py-2"
              style={{ borderColor: "var(--av-border)" }}
            >
              <Toggle
                checked={integrations.discordRpcEnabled}
                onChange={(v) =>
                  applyPatch({ integrations: { discordRpcEnabled: v } })
                }
                label="Discord RPC"
                description="Показывать текущий трек, обложку и таймер в статусе Discord."
              />
              <Toggle
                checked={integrations.minimizeToTray}
                onChange={(v) =>
                  applyPatch({ integrations: { minimizeToTray: v } })
                }
                label="Сворачивать в трей"
                description="Оставлять плеер работать при закрытии окна."
              />
              <Toggle
                checked={integrations.globalHotkeysEnabled}
                onChange={(v) =>
                  applyPatch({ integrations: { globalHotkeysEnabled: v } })
                }
                label="Глобальные горячие клавиши"
                description="Media Play/Pause, Next, Prev и Ctrl+Alt+P / Right / Left."
              />
            </div>

            <div className="av-surface space-y-2.5 p-4">
              <div className="flex items-center justify-between gap-2">
                <div className="text-[12px] font-medium">
                  Discord Application ID
                </div>
                <button
                  type="button"
                  onClick={() =>
                    invoke<string>("discord_get_status")
                      .then(setDiscordStatus)
                      .catch(() => {})
                  }
                  className="av-btn h-7 px-2.5 text-[11px]"
                >
                  Обновить статус
                </button>
              </div>
              <p
                className="text-[11px] leading-relaxed"
                style={{ color: "var(--av-text-muted)" }}
              >
                Создайте приложение «Avero Music» на
                discord.com/developers/applications и скопируйте Application ID
                сюда — тогда в Discord будет отображаться «Слушает Avero Music».
              </p>
              <input
                type="text"
                aria-label="Discord Application ID"
                placeholder="Например: 1234567890123456789"
                value={integrations.discordClientId ?? ""}
                onChange={(e) =>
                  applyPatch({
                    integrations: { discordClientId: e.target.value },
                  })
                }
                className="av-input w-full"
              />
              {discordStatus && (
                <div
                  className="text-[11px]"
                  style={{ color: "var(--av-text-subtle)" }}
                >
                  Статус Discord RPC: {discordStatus}
                </div>
              )}
            </div>

            <div className="av-surface space-y-2.5 p-4">
              <div className="flex items-center justify-between gap-2">
                <div>
                  <div className="text-[12px] font-medium">
                    Обновления и мост Avero Browser
                  </div>
                  <div
                    className="mt-0.5 text-[11px]"
                    style={{ color: "var(--av-text-muted)" }}
                  >
                    Текущая версия: v{updateState.info?.currentVersion ?? "0.4.1"}
                  </div>
                </div>
                <button
                  type="button"
                  disabled={updateState.checking}
                  onClick={() => {
                    setUpdateState((s) => ({ ...s, checking: true, error: null }));
                    checkForUpdates(true)
                      .then((info) => {
                        if (info) {
                          setUpdateState({ checking: false, error: null, info });
                        } else {
                          setUpdateState((s) => ({
                            ...s,
                            checking: false,
                            error: "Не удалось проверить обновления",
                          }));
                        }
                      })
                      .catch((e) =>
                        setUpdateState((s) => ({
                          ...s,
                          checking: false,
                          error: String(e),
                        }))
                      );
                  }}
                  className="av-btn h-7 px-2.5 text-[11px]"
                >
                  {updateState.checking
                    ? "Проверка..."
                    : "Проверить обновления"}
                </button>
              </div>
              {updateState.error && (
                <div
                  className="text-[11px]"
                  style={{ color: "var(--av-danger)" }}
                >
                  {updateState.error}
                </div>
              )}
              {updateState.info && !updateState.error && (
                <div className="flex flex-wrap items-center justify-between gap-2 text-[11.5px]">
                  <span style={{ color: "var(--av-text-muted)" }}>
                    {updateState.info.hasUpdate
                      ? `Доступна новая версия v${updateState.info.latestVersion}`
                      : `У вас установлена последняя версия (v${updateState.info.currentVersion})`}
                  </span>
                  {updateState.info.hasUpdate && (
                    <button
                      type="button"
                      onClick={() =>
                        invoke("open_release_url", {
                          url:
                            updateState.info?.downloadUrl ||
                            updateState.info?.releaseUrl,
                        }).catch(() => {})
                      }
                      className="av-btn-primary h-7 px-2.5 text-[11px]"
                    >
                      Скачать
                    </button>
                  )}
                </div>
              )}
              <div
                className="border-t pt-2 text-[11px] leading-relaxed"
                style={{
                  borderColor: "var(--av-border)",
                  color: "var(--av-text-subtle)",
                }}
              >
                Локальный мост для Avero Browser активен. Файл обнаружения:{" "}
                <code className="text-[10.5px]">
                  %LOCALAPPDATA%\Avero\music-bridge.json
                </code>
              </div>
            </div>
          </div>
        )}
      </div>
    </div>
  );
}

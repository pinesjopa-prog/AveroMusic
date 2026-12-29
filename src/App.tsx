import { useEffect } from "react";
import { useSettingsStore } from "./store/useSettingsStore";
import { useMusicStore } from "./store/useMusicStore";
import { MainWindow } from "./windows/MainWindow";

export function App() {
  const initSettings = useSettingsStore((s) => s.init);
  const initAuth = useMusicStore((s) => s.initAuth);

  useEffect(() => {
    let cleanupSettings: (() => void) | undefined;
    let cleanupAuth: (() => void) | undefined;
    initSettings().then((fn) => {
      cleanupSettings = fn;
    });
    initAuth().then((fn) => {
      cleanupAuth = fn;
    });
    return () => {
      if (cleanupSettings) cleanupSettings();
      if (cleanupAuth) cleanupAuth();
    };
  }, [initSettings, initAuth]);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (!e.ctrlKey && !e.metaKey) return;
      const store = useSettingsStore.getState();
      const current = store.settings.appearance.uiScale ?? 1.05;
      if (e.key === "=" || e.key === "+") {
        e.preventDefault();
        const next = Math.min(1.5, Math.round((current + 0.05) * 100) / 100);
        store.patchSettings({ appearance: { uiScale: next } });
      } else if (e.key === "-") {
        e.preventDefault();
        const next = Math.max(0.85, Math.round((current - 0.05) * 100) / 100);
        store.patchSettings({ appearance: { uiScale: next } });
      } else if (e.key === "0") {
        e.preventDefault();
        store.patchSettings({ appearance: { uiScale: 1.0 } });
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  useEffect(() => {
    const onSpace = (e: KeyboardEvent) => {
      if (e.code !== "Space" || e.ctrlKey || e.metaKey || e.altKey) return;
      const tag = (e.target as HTMLElement | null)?.tagName?.toLowerCase();
      if (tag === "input" || tag === "textarea" || tag === "select" || tag === "button") {
        return;
      }
      e.preventDefault();
      useMusicStore.getState().togglePlayPause();
    };
    window.addEventListener("keydown", onSpace);
    return () => window.removeEventListener("keydown", onSpace);
  }, []);

  return <MainWindow />;
}

export default App;

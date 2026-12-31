import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  AlignLeft,
  ArrowLeft,
  Check,
  ChevronDown,
  ChevronUp,
  Disc3,
  Download,
  EyeOff,
  Globe,
  Heart,
  Home,
  ListMusic,
  ListOrdered,
  ListPlus,
  Loader2,
  Lock,
  LogIn,
  Maximize2,
  Minimize2,
  Minus,
  Music2,
  Pause,
  Pencil,
  PictureInPicture2,
  Play,
  Plus,
  Radio,
  RefreshCw,
  Repeat,
  Repeat1,
  Search,
  Settings,
  Shuffle,
  SkipBack,
  SkipForward,
  SlidersHorizontal,
  Snowflake,
  Square,
  Tag,
  Trash2,
  Users,
  Volume2,
  X,
} from "lucide-react";
import { SettingsView } from "../components/SettingsView";
import { SnowfallOverlay, TitlebarGarland } from "../components/WinterOverlay";
import {
  CoverThumb,
  EmptyState,
  MediaCard,
  TrackTableSkeleton,
} from "../components/MediaUi";
import { useSettingsStore } from "../store/useSettingsStore";
import { useMusicStore } from "../store/useMusicStore";
import type { Label, Track } from "../types/music";

type SectionId =
  | "home"
  | "wave"
  | "search"
  | "likes"
  | "playlists"
  | "albums"
  | "artists"
  | "label"
  | "downloads"
  | "settings";

interface NavItem {
  id: SectionId;
  label: string;
  icon: typeof Home;
}

const DISCOVER_ITEMS: NavItem[] = [
  { id: "home", label: "Главная", icon: Home },
  { id: "wave", label: "Моя волна", icon: Radio },
  { id: "search", label: "Поиск", icon: Search },
];

const LIBRARY_ITEMS: NavItem[] = [
  { id: "likes", label: "Любимые треки", icon: Heart },
  { id: "playlists", label: "Плейлисты", icon: ListMusic },
  { id: "albums", label: "Альбомы", icon: Disc3 },
  { id: "artists", label: "Исполнители", icon: Users },
  { id: "downloads", label: "Загрузки", icon: Download },
];

function formatDuration(ms: number): string {
  const totalSec = Math.floor(ms / 1000);
  const mins = Math.floor(totalSec / 60);
  const secs = totalSec % 60;
  return `${mins}:${secs.toString().padStart(2, "0")}`;
}

function artistsLabel(track: Track): string {
  return track.artists.map((a) => a.name).join(", ") || "Неизвестный исполнитель";
}

function TrackTable({
  tracks,
  selectedId,
  onSelect,
  onToggleLike,
  onAddToPlaylist,
  onDownload,
  onStartWave,
  onRemove,
  onOpenArtist,
  onOpenAlbum,
  onMoveUp,
  onMoveDown,
  removeLabel = "Удалить",
  downloadedIds,
  downloadingIds,
  emptyTitle = "Список пуст",
  emptyDescription = "В этом разделе пока нет треков.",
}: {
  tracks: Track[];
  selectedId?: string;
  onSelect: (t: Track) => void;
  onToggleLike: (t: Track) => void;
  onAddToPlaylist?: (t: Track) => void;
  onDownload?: (t: Track) => void;
  onStartWave?: (t: Track) => void;
  onRemove?: (t: Track) => void;
  onOpenArtist?: (artistId: string) => void;
  onOpenAlbum?: (albumId: string) => void;
  onMoveUp?: (index: number) => void;
  onMoveDown?: (index: number) => void;
  removeLabel?: string;
  downloadedIds?: Set<string>;
  downloadingIds?: Set<string>;
  emptyTitle?: string;
  emptyDescription?: string;
}) {
  const [visibleLimit, setVisibleLimit] = useState(80);
  useEffect(() => {
    setVisibleLimit(80);
  }, [tracks.length]);

  if (tracks.length === 0) {
    return (
      <EmptyState
        icon={<Music2 className="h-4 w-4" />}
        title={emptyTitle}
        description={emptyDescription}
      />
    );
  }

  const visibleTracks = tracks.slice(0, visibleLimit);

  return (
    <div
      className="overflow-hidden border"
      style={{
        borderColor: "var(--av-border)",
        borderRadius: "var(--av-radius-lg)",
        background: "var(--av-bg-elevated)",
      }}
    >
      <div
        className="grid grid-cols-[36px_1fr_180px_54px_138px] items-center border-b px-3 py-1.5 text-[10.5px] font-medium uppercase tracking-wider"
        style={{
          borderColor: "var(--av-border)",
          color: "var(--av-text-subtle)",
        }}
      >
        <span>#</span>
        <span>Название</span>
        <span>Альбом</span>
        <span className="text-right">Время</span>
        <span className="text-right">Действия</span>
      </div>
      <div>
        {visibleTracks.map((track, idx) => {
          const active = selectedId === track.id;
          const isDownloaded = downloadedIds?.has(track.id) ?? false;
          const isDownloading = downloadingIds?.has(track.id) ?? false;
          return (
            <div
              key={`${track.id}-${idx}`}
              role="button"
              tabIndex={0}
              onClick={() => onSelect(track)}
              onKeyDown={(e) => {
                if (e.key === "Enter" || e.key === " ") {
                  e.preventDefault();
                  onSelect(track);
                }
              }}
              className={`av-track-row grid cursor-pointer grid-cols-[36px_1fr_180px_54px_138px] items-center px-3 text-[12.5px] ${
                active ? "av-track-row-active" : ""
              }`}
            >
              <span
                className="tabular-nums text-[11px]"
                style={{
                  color: active ? "var(--av-accent)" : "var(--av-text-subtle)",
                  fontWeight: active ? 600 : 400,
                }}
              >
                {idx + 1}
              </span>
              <div className="flex min-w-0 items-center gap-2.5 pr-3">
                <CoverThumb src={track.coverUrl} alt={track.title} />
                <div className="min-w-0">
                  <div
                    className="flex items-center gap-1.5 truncate font-medium leading-tight"
                    style={{
                      color: active ? "var(--av-accent)" : "var(--av-text)",
                    }}
                  >
                    <span className="truncate">{track.title}</span>
                    {track.providerId !== "yandex" && (
                      <span
                        className="shrink-0 rounded-[3px] border px-1 py-0 text-[9px] font-semibold uppercase tracking-wide"
                        style={{
                          borderColor: "var(--av-border-strong)",
                          color: "var(--av-text-muted)",
                        }}
                      >
                        {track.providerId === "youtube" ? "YT" : "SC"}
                      </span>
                    )}
                  </div>
                  <div
                    className="truncate text-[11px] leading-tight"
                    style={{ color: "var(--av-text-muted)" }}
                  >
                    {track.providerId === "yandex" &&
                    onOpenArtist &&
                    track.artists.length > 0
                      ? track.artists.map((ar, ai) => (
                          <span key={`${ar.id}-${ai}`}>
                            {ai > 0 && ", "}
                            <button
                              type="button"
                              onClick={(e) => {
                                e.stopPropagation();
                                onOpenArtist(ar.id);
                              }}
                              className="cursor-pointer hover:underline"
                            >
                              {ar.name}
                            </button>
                          </span>
                        ))
                      : artistsLabel(track)}
                  </div>
                </div>
              </div>
              <span
                className="truncate pr-3 text-[11.5px]"
                style={{ color: "var(--av-text-muted)" }}
              >
                {track.album && track.providerId === "yandex" && onOpenAlbum ? (
                  <button
                    type="button"
                    onClick={(e) => {
                      e.stopPropagation();
                      onOpenAlbum(track.album!.id);
                    }}
                    className="cursor-pointer truncate hover:underline"
                  >
                    {track.album.title}
                  </button>
                ) : (
                  track.album?.title ?? "—"
                )}
              </span>
              <span
                className="text-right tabular-nums text-[11.5px]"
                style={{ color: "var(--av-text-subtle)" }}
              >
                {formatDuration(track.durationMs)}
              </span>
              <div className="flex items-center justify-end gap-0.5">
                <button
                  type="button"
                  aria-label={
                    track.liked ? "Убрать из любимых" : "Добавить в любимые"
                  }
                  onClick={(e) => {
                    e.stopPropagation();
                    onToggleLike(track);
                  }}
                  className="av-icon-btn h-6 w-6"
                  style={{
                    color: track.liked
                      ? "var(--av-accent)"
                      : "var(--av-text-subtle)",
                  }}
                  title={
                    track.liked ? "Убрать из любимых" : "Добавить в любимые"
                  }
                >
                  <Heart
                    className="h-3.5 w-3.5"
                    fill={track.liked ? "currentColor" : "none"}
                  />
                </button>
                {onStartWave && track.providerId === "yandex" && (
                  <button
                    type="button"
                    aria-label="Волна по треку"
                    onClick={(e) => {
                      e.stopPropagation();
                      onStartWave(track);
                    }}
                    className="av-icon-btn h-6 w-6"
                    title="Запустить волну по этому треку"
                  >
                    <Radio className="h-3.5 w-3.5" />
                  </button>
                )}
                {onAddToPlaylist && track.providerId === "yandex" && (
                  <button
                    type="button"
                    aria-label="Добавить в плейлист"
                    onClick={(e) => {
                      e.stopPropagation();
                      onAddToPlaylist(track);
                    }}
                    className="av-icon-btn h-6 w-6"
                    title="Добавить в плейлист"
                  >
                    <ListPlus className="h-3.5 w-3.5" />
                  </button>
                )}
                {onDownload && (
                  <button
                    type="button"
                    aria-label={isDownloaded ? "Скачано" : "Скачать"}
                    disabled={isDownloading}
                    onClick={(e) => {
                      e.stopPropagation();
                      if (!isDownloaded) onDownload(track);
                    }}
                    className="av-icon-btn h-6 w-6"
                    style={{
                      color: isDownloaded
                        ? "var(--av-success)"
                        : "var(--av-text-subtle)",
                    }}
                    title={isDownloaded ? "Уже в загрузках" : "Скачать трек"}
                  >
                    {isDownloading ? (
                      <Loader2 className="h-3.5 w-3.5 animate-spin" />
                    ) : isDownloaded ? (
                      <Check className="h-3.5 w-3.5" />
                    ) : (
                      <Download className="h-3.5 w-3.5" />
                    )}
                  </button>
                )}
                {onMoveUp && (
                  <button
                    type="button"
                    aria-label="Поднять выше"
                    disabled={idx === 0}
                    onClick={(e) => {
                      e.stopPropagation();
                      onMoveUp(idx);
                    }}
                    className="av-icon-btn h-6 w-6 disabled:opacity-30"
                    title="Поднять выше"
                  >
                    <ChevronUp className="h-3.5 w-3.5" />
                  </button>
                )}
                {onMoveDown && (
                  <button
                    type="button"
                    aria-label="Опустить ниже"
                    disabled={idx >= tracks.length - 1}
                    onClick={(e) => {
                      e.stopPropagation();
                      onMoveDown(idx);
                    }}
                    className="av-icon-btn h-6 w-6 disabled:opacity-30"
                    title="Опустить ниже"
                  >
                    <ChevronDown className="h-3.5 w-3.5" />
                  </button>
                )}
                {onRemove && (
                  <button
                    type="button"
                    aria-label={removeLabel}
                    onClick={(e) => {
                      e.stopPropagation();
                      onRemove(track);
                    }}
                    className="av-icon-btn h-6 w-6"
                    style={{ color: "var(--av-text-subtle)" }}
                    title={removeLabel}
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                  </button>
                )}
              </div>
            </div>
          );
        })}
      </div>
      {tracks.length > visibleLimit && (
        <div
          className="flex justify-center border-t p-2"
          style={{ borderColor: "var(--av-border)" }}
        >
          <button
            type="button"
            onClick={() => setVisibleLimit((n) => n + 80)}
            className="av-btn"
          >
            Показать ещё ({tracks.length - visibleLimit})
          </button>
        </div>
      )}
    </div>
  );
}

function AuthGate() {
  const { authBusy, authError, startOAuth, loginWithToken } = useMusicStore();
  const [token, setToken] = useState("");

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!token.trim()) return;
    await loginWithToken(token.trim());
    setToken("");
  };

  return (
    <div className="av-surface max-w-[480px] p-5">
      <div className="text-[14px] font-semibold">Вход в Яндекс Музыку</div>
      <p
        className="mt-1 text-[12px] leading-relaxed"
        style={{ color: "var(--av-text-muted)" }}
      >
        Авторизуйтесь через встроенное окно Яндекса или вставьте OAuth-токен
        вручную. Токен сохраняется локально в конфиге приложения.
      </p>
      <div className="mt-4 flex flex-col gap-3">
        <button
          type="button"
          disabled={authBusy}
          onClick={startOAuth}
          className="av-btn-primary w-fit"
        >
          <LogIn className="h-3.5 w-3.5" />
          <span>Войти через Яндекс</span>
        </button>

        <form onSubmit={handleSubmit} className="flex gap-2">
          <input
            type="password"
            value={token}
            onChange={(e) => setToken(e.target.value)}
            placeholder="Вставить OAuth-токен вручную..."
            aria-label="OAuth-токен Яндекс Музыки"
            className="av-input flex-1"
          />
          <button
            type="submit"
            disabled={authBusy || !token.trim()}
            className="av-btn"
          >
            Войти
          </button>
        </form>
        {authError && (
          <div
            className="text-[11.5px]"
            style={{ color: "var(--av-danger)" }}
            role="alert"
          >
            {authError}
          </div>
        )}
      </div>
    </div>
  );
}

export function MainWindow() {
  const { settings, patchSettings } = useSettingsStore();
  const isWinter =
    settings.appearance.theme === "winter-night" ||
    settings.appearance.snowfall;
  const music = useMusicStore();
  const [section, setSection] = useState<SectionId>("home");
  const [playlistModalTrack, setPlaylistModalTrack] = useState<Track | null>(
    null
  );
  const [newPlaylistName, setNewPlaylistName] = useState("");
  const [lyricsFullscreen, setLyricsFullscreen] = useState(false);
  const [miniMode, setMiniMode] = useState(false);
  const [scrubMs, setScrubMs] = useState<number | null>(null);

  const toggleMiniMode = async (next: boolean) => {
    setMiniMode(next);
    try {
      await invoke("set_mini_player", { enabled: next });
    } catch {
      // Ignore outside Tauri
    }
  };
  const activeLyricRef = useRef<HTMLButtonElement | null>(null);
  const activeFullLyricRef = useRef<HTMLButtonElement | null>(null);
  const lastUpdateCheckRef = useRef<number>(0);

  const [creatingPlaylist, setCreatingPlaylist] = useState(false);
  const [createPlaylistValue, setCreatePlaylistValue] = useState("");
  const [renamingPlaylist, setRenamingPlaylist] = useState(false);
  const [renamePlaylistValue, setRenamePlaylistValue] = useState("");
  const [confirmDeletePlaylistId, setConfirmDeletePlaylistId] = useState<
    string | null
  >(null);

  const goToArtist = (artistId: string) => {
    setSection("artists");
    music.openArtist(artistId);
  };

  const goToAlbum = (albumId: string) => {
    setSection("albums");
    music.openAlbum(albumId);
  };

  const goToLabel = (label: Label) => {
    setSection("label");
    music.openLabel(label);
  };

  useEffect(() => {
    const runCheck = () => {
      lastUpdateCheckRef.current = Date.now();
      music.checkForUpdates();
    };
    const timer = window.setTimeout(runCheck, 2000);
    const interval = window.setInterval(runCheck, 15 * 60 * 1000);
    const onFocus = () => {
      if (Date.now() - lastUpdateCheckRef.current > 2 * 60 * 1000) {
        runCheck();
      }
    };
    window.addEventListener("focus", onFocus);
    return () => {
      window.clearTimeout(timer);
      window.clearInterval(interval);
      window.removeEventListener("focus", onFocus);
    };
  }, []);

  const downloadedIds = new Set(music.downloads.map((d) => d.track.id));
  const downloadingIds = new Set(music.downloadingIds);
  const totalDownloadMb = (
    music.downloads.reduce((acc, d) => acc + d.sizeBytes, 0) /
    (1024 * 1024)
  ).toFixed(1);

  const activeLyricIdx = music.selectedLyrics?.synced
    ? music.selectedLyrics.lines.reduce(
        (acc, line, i) => (line.timeMs <= music.positionMs + 200 ? i : acc),
        -1
      )
    : -1;

  useEffect(() => {
    if (music.lyricsOpen && activeLyricRef.current) {
      activeLyricRef.current.scrollIntoView({
        behavior: "smooth",
        block: "center",
      });
    }
    if (lyricsFullscreen && activeFullLyricRef.current) {
      activeFullLyricRef.current.scrollIntoView({
        behavior: "smooth",
        block: "center",
      });
    }
  }, [activeLyricIdx, music.lyricsOpen, lyricsFullscreen]);

  useEffect(() => {
    if (!lyricsFullscreen) return;
    const onEsc = (e: KeyboardEvent) => {
      if (e.key === "Escape") setLyricsFullscreen(false);
    };
    window.addEventListener("keydown", onEsc);
    return () => window.removeEventListener("keydown", onEsc);
  }, [lyricsFullscreen]);

  useEffect(() => {
    if (!music.account) return;
    if (section === "likes" || section === "home") {
      if (music.likedTracks.length === 0) music.loadLikedTracks();
    }
    if (section === "playlists" || section === "home") {
      if (music.playlists.length === 0) music.loadPlaylists();
    }
    if (section === "albums" && music.likedAlbums.length === 0) {
      music.loadLikedAlbums();
    }
    if (section === "artists" && music.likedArtists.length === 0) {
      music.loadLikedArtists();
    }
    if (section === "wave" && !music.waveSession) {
      music.loadWave();
    }
  }, [section, music.account]);

  useEffect(() => {
    if (section !== "search") return;
    const timer = setTimeout(() => {
      music.runSearch(music.searchQuery);
    }, 350);
    return () => clearTimeout(timer);
  }, [music.searchQuery, section]);

  const patternClass = `av-pattern-${settings.appearance.backgroundPattern}`;
  const isSettings = section === "settings";

  const hasSearchResults =
    music.searchResult &&
    (music.searchResult.tracks.length > 0 ||
      music.searchResult.albums.length > 0 ||
      music.searchResult.artists.length > 0 ||
      music.searchResult.playlists.length > 0);

  const startWaveFromTrack = (track: Track) => {
    setSection("wave");
    music.startWaveByTrack(track);
  };

  if (miniMode) {
    return (
      <div
        className="flex h-screen w-screen select-none flex-col justify-between overflow-hidden border p-3"
        style={{
          background: "var(--av-player)",
          color: "var(--av-text)",
          borderColor: "var(--av-border-strong)",
        }}
      >
        <div className="flex items-center gap-2.5" data-tauri-drag-region>
          <CoverThumb
            src={music.selectedTrack?.coverUrl}
            alt={music.selectedTrack?.title ?? ""}
            sizeClass="h-11 w-11"
            iconSizeClass="h-5 w-5"
          />
          <div className="min-w-0 flex-1" data-tauri-drag-region>
            <div className="truncate text-[12.5px] font-semibold">
              {music.selectedTrack?.title ?? "Ничего не выбрано"}
            </div>
            <div
              className="truncate text-[11px]"
              style={{ color: "var(--av-text-muted)" }}
            >
              {music.selectedTrack
                ? artistsLabel(music.selectedTrack)
                : "Avero Music"}
            </div>
          </div>
          {music.selectedTrack && (
            <button
              type="button"
              aria-label="Лайк"
              onClick={() => music.toggleLike(music.selectedTrack!)}
              className="av-icon-btn h-7 w-7 shrink-0"
              style={{
                color: music.selectedTrack.liked
                  ? "var(--av-accent)"
                  : "var(--av-text-subtle)",
              }}
            >
              <Heart
                className="h-3.5 w-3.5"
                fill={music.selectedTrack.liked ? "currentColor" : "none"}
              />
            </button>
          )}
          <button
            type="button"
            aria-label="Развернуть"
            title="Вернуться в полный режим"
            onClick={() => toggleMiniMode(false)}
            className="av-icon-btn h-7 w-7 shrink-0"
          >
            <Maximize2 className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            aria-label="Закрыть"
            title="Свернуть в трей"
            onClick={() => invoke("window_close").catch(() => {})}
            className="av-icon-btn h-7 w-7 shrink-0 hover:!bg-[#dc2626] hover:!text-white"
          >
            <X className="h-3.5 w-3.5" />
          </button>
        </div>

        <div className="flex items-center gap-2.5 pt-2">
          <div className="flex items-center gap-1">
            <button
              type="button"
              aria-label="Предыдущий"
              onClick={music.playPrev}
              className="av-icon-btn h-7 w-7"
            >
              <SkipBack className="h-3.5 w-3.5" />
            </button>
            <button
              type="button"
              aria-label={music.isPlaying ? "Пауза" : "Воспроизвести"}
              onClick={music.togglePlayPause}
              className="flex h-7 w-7 cursor-pointer items-center justify-center rounded-full text-white"
              style={{ background: "var(--av-accent)" }}
            >
              {music.isPlaying ? (
                <Pause className="h-3 w-3 fill-current" />
              ) : (
                <Play className="h-3 w-3 translate-x-[0.5px] fill-current" />
              )}
            </button>
            <button
              type="button"
              aria-label="Следующий"
              onClick={() => music.playNext(false)}
              className="av-icon-btn h-7 w-7"
            >
              <SkipForward className="h-3.5 w-3.5" />
            </button>
          </div>
          <span
            className="w-8 text-right text-[10px] tabular-nums"
            style={{ color: "var(--av-text-subtle)" }}
          >
            {formatDuration(scrubMs ?? music.positionMs)}
          </span>
          <input
            type="range"
            min={0}
            max={Math.max(1, music.durationMs)}
            value={Math.min(
              scrubMs ?? music.positionMs,
              Math.max(1, music.durationMs)
            )}
            onChange={(e) => setScrubMs(Number(e.target.value))}
            onPointerUp={(e) => {
              const val = Number((e.target as HTMLInputElement).value);
              setScrubMs(null);
              music.seek(val);
            }}
            className="h-1 flex-1 cursor-pointer appearance-none rounded-sm"
            style={{
              accentColor: "var(--av-accent)",
              background: "var(--av-border-strong)",
            }}
          />
          <span
            className="w-8 text-[10px] tabular-nums"
            style={{ color: "var(--av-text-subtle)" }}
          >
            {formatDuration(music.durationMs)}
          </span>
        </div>
      </div>
    );
  }

  return (
    <div
      className="flex h-screen w-screen flex-col overflow-hidden"
      style={{ background: "var(--av-bg)", color: "var(--av-text)" }}
    >
      {settings.appearance.snowfall && <SnowfallOverlay />}
      {/* Unified custom titlebar */}
      <header
        data-tauri-drag-region
        onDoubleClick={() => invoke("window_toggle_maximize").catch(() => {})}
        className="relative flex h-[34px] shrink-0 select-none items-center justify-between border-b"
        style={{
          background: "var(--av-sidebar)",
          borderColor: "var(--av-border)",
        }}
      >
        {isWinter && <TitlebarGarland />}
        <div
          data-tauri-drag-region
          className="flex h-full w-[216px] shrink-0 items-center justify-between border-r px-3.5"
          style={{ borderColor: "var(--av-border)" }}
        >
          <div className="flex items-center gap-2" data-tauri-drag-region>
            {isWinter ? (
              <Snowflake
                className="h-3.5 w-3.5 shrink-0"
                style={{ color: "var(--av-accent)" }}
              />
            ) : (
              <span
                className="h-2.5 w-2.5 rounded-[2px]"
                style={{ background: "var(--av-accent)" }}
              />
            )}
            <span className="text-[12px] font-semibold tracking-tight">
              AVERO MUSIC
            </span>
          </div>
          <span
            className="text-[10px] tabular-nums"
            style={{ color: "var(--av-text-subtle)" }}
          >
            0.4
          </span>
        </div>

        <div data-tauri-drag-region className="h-full flex-1" />

        <div className="flex h-full shrink-0 items-center">
          <button
            type="button"
            aria-label="Новогодний режим"
            title={
              isWinter
                ? "Выключить новогодний режим"
                : "Включить новогодний режим"
            }
            onClick={() => {
              if (isWinter) {
                patchSettings({
                  appearance: {
                    theme: "apple-dark",
                    snowfall: false,
                    accentColor: "#fa2d48",
                  },
                });
              } else {
                patchSettings({
                  appearance: {
                    theme: "winter-night",
                    snowfall: true,
                    accentColor: "#f59e0b",
                  },
                });
              }
            }}
            className="flex h-full w-9 cursor-pointer items-center justify-center transition-colors hover:bg-[var(--av-hover)]"
            style={{
              color: isWinter ? "var(--av-accent)" : "var(--av-text-muted)",
            }}
          >
            <Snowflake className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            aria-label="Свернуть"
            onClick={() => invoke("window_minimize").catch(() => {})}
            className="flex h-full w-11 cursor-pointer items-center justify-center transition-colors hover:bg-[var(--av-hover)]"
            style={{ color: "var(--av-text-muted)" }}
          >
            <Minus className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            aria-label="Развернуть"
            onClick={() => invoke("window_toggle_maximize").catch(() => {})}
            className="flex h-full w-11 cursor-pointer items-center justify-center transition-colors hover:bg-[var(--av-hover)]"
            style={{ color: "var(--av-text-muted)" }}
          >
            <Square className="h-3 w-3" />
          </button>
          <button
            type="button"
            aria-label="Закрыть"
            onClick={() => invoke("window_close").catch(() => {})}
            className="flex h-full w-11 cursor-pointer items-center justify-center transition-colors hover:bg-[#dc2626] hover:text-white"
            style={{ color: "var(--av-text-muted)" }}
          >
            <X className="h-3.5 w-3.5" />
          </button>
        </div>
      </header>

      <div className="flex min-h-0 flex-1 overflow-hidden">
        {/* Sidebar */}
        <aside
          className="flex w-[216px] shrink-0 select-none flex-col border-r"
          style={{
            background: "var(--av-sidebar)",
            borderColor: "var(--av-border)",
          }}
        >
          {/* Search trigger */}
          <div className="px-2.5 pt-2.5 pb-2">
            <button
              type="button"
              onClick={() => setSection("search")}
              className="flex h-8 w-full cursor-pointer items-center gap-2 border px-2.5 text-left text-[12px] transition-colors hover:bg-[var(--av-hover)]"
              style={{
                background: "var(--av-bg-elevated)",
                borderColor: "var(--av-border)",
                borderRadius: "var(--av-radius)",
                color: "var(--av-text-muted)",
              }}
            >
              <Search className="h-3.5 w-3.5 shrink-0" />
              <span>Поиск...</span>
            </button>
          </div>

          {/* Navigation */}
          <nav className="flex-1 overflow-y-auto px-2 py-1" aria-label="Основная навигация">
            <div
              className="px-2 pb-1 text-[10px] font-medium uppercase tracking-wider"
              style={{ color: "var(--av-text-subtle)" }}
            >
              Слушать
            </div>
            <div className="mb-3 flex flex-col gap-0.5">
              {DISCOVER_ITEMS.filter(
                (item) =>
                  !settings.appearance.hiddenNavItems?.includes(item.id)
              ).map(({ id, label, icon: Icon }) => {
                const active = section === id;
                return (
                  <button
                    key={id}
                    type="button"
                    onClick={() => setSection(id)}
                    aria-current={active ? "page" : undefined}
                    className={`av-nav-item flex items-center gap-2.5 text-left text-[12.5px] ${
                      active ? "av-nav-item-active" : ""
                    }`}
                  >
                    <Icon
                      className="h-3.5 w-3.5 shrink-0"
                      style={{
                        color: active
                          ? "var(--av-accent)"
                          : "var(--av-text-muted)",
                      }}
                    />
                    <span>{label}</span>
                  </button>
                );
              })}
            </div>

            <div
              className="px-2 pb-1 text-[10px] font-medium uppercase tracking-wider"
              style={{ color: "var(--av-text-subtle)" }}
            >
              Медиатека
            </div>
            <div className="flex flex-col gap-0.5">
              {LIBRARY_ITEMS.filter(
                (item) =>
                  !settings.appearance.hiddenNavItems?.includes(item.id)
              ).map(({ id, label, icon: Icon }) => {
                const active = section === id;
                return (
                  <button
                    key={id}
                    type="button"
                    onClick={() => setSection(id)}
                    aria-current={active ? "page" : undefined}
                    className={`av-nav-item flex items-center gap-2.5 text-left text-[12.5px] ${
                      active ? "av-nav-item-active" : ""
                    }`}
                  >
                    <Icon
                      className="h-3.5 w-3.5 shrink-0"
                      style={{
                        color: active
                          ? "var(--av-accent)"
                          : "var(--av-text-muted)",
                      }}
                    />
                    <span>{label}</span>
                  </button>
                );
              })}
            </div>
          </nav>

          {/* Account & Settings */}
          <div
            className="border-t p-2"
            style={{ borderColor: "var(--av-border)" }}
          >
            {music.updateInfo?.hasUpdate && !music.updateDismissed && (
              <div
                className="mb-1.5 border p-2 text-[11px]"
                style={{
                  borderColor: "var(--av-accent)",
                  borderRadius: "var(--av-radius)",
                  background: "var(--av-accent-soft)",
                }}
              >
                <div className="mb-1.5 flex items-center justify-between gap-1.5">
                  <div className="flex min-w-0 items-center gap-1.5">
                    <Download
                      className="h-3 w-3 shrink-0"
                      style={{ color: "var(--av-accent)" }}
                    />
                    <span className="truncate font-medium">
                      Доступно v{music.updateInfo.latestVersion}
                    </span>
                  </div>
                  <button
                    type="button"
                    aria-label="Скрыть уведомление об обновлении"
                    onClick={() => music.dismissUpdate()}
                    className="av-icon-btn h-5 w-5 shrink-0"
                  >
                    <X className="h-3 w-3" />
                  </button>
                </div>
                <div className="flex items-center gap-1">
                  <button
                    type="button"
                    onClick={() =>
                      invoke("open_release_url", {
                        url:
                          music.updateInfo?.downloadUrl ||
                          music.updateInfo?.releaseUrl,
                      }).catch(() => {})
                    }
                    className="av-btn-primary h-6 flex-1 px-2 text-[10.5px]"
                  >
                    Скачать
                  </button>
                  <button
                    type="button"
                    onClick={() =>
                      invoke("open_release_url", {
                        url: music.updateInfo?.releaseUrl,
                      }).catch(() => {})
                    }
                    className="av-btn h-6 px-2 text-[10.5px]"
                  >
                    Инфо
                  </button>
                </div>
              </div>
            )}
            <div
              className="mb-1.5 flex items-center justify-between gap-2 border px-2.5 py-1.5"
              style={{
                borderColor: "var(--av-border)",
                borderRadius: "var(--av-radius)",
                background: "var(--av-bg-elevated)",
              }}
            >
              <div className="min-w-0">
                <div className="truncate text-[11.5px] font-medium">
                  {music.account ? music.account.displayName : "Яндекс Музыка"}
                </div>
                <div
                  className="truncate text-[10.5px]"
                  style={{ color: "var(--av-text-muted)" }}
                >
                  {music.account
                    ? music.account.hasPlus
                      ? "Плюс активен"
                      : `@${music.account.login}`
                    : "Не подключено"}
                </div>
              </div>
              {music.account ? (
                <span
                  className="h-2 w-2 shrink-0 rounded-full"
                  style={{ background: "var(--av-success)" }}
                  title="Подключено"
                />
              ) : (
                <button
                  type="button"
                  onClick={() => setSection("settings")}
                  className="cursor-pointer text-[11px] font-medium"
                  style={{ color: "var(--av-accent)" }}
                >
                  Войти
                </button>
              )}
            </div>

            <button
              type="button"
              onClick={() => setSection("settings")}
              aria-current={isSettings ? "page" : undefined}
              className={`av-nav-item flex w-full items-center gap-2.5 text-[12.5px] ${
                isSettings ? "av-nav-item-active" : ""
              }`}
            >
              <Settings
                className="h-3.5 w-3.5"
                style={{
                  color: isSettings
                    ? "var(--av-accent)"
                    : "var(--av-text-muted)",
                }}
              />
              <span>Настройки</span>
            </button>
          </div>
        </aside>

        {/* Main Content */}
        <main
          className={`flex min-w-0 flex-1 flex-col overflow-y-auto ${patternClass}`}
          style={{ padding: "var(--av-pad-y) var(--av-pad-x)" }}
        >
          {isSettings ? (
            <SettingsView />
          ) : !music.account && section !== "downloads" && section !== "search" ? (
            <div>
              <header
                className="mb-4 flex items-center justify-between gap-4 border-b pb-3"
                style={{ borderColor: "var(--av-border)" }}
              >
                <h1 className="text-[18px] font-semibold tracking-tight">
                  Подключение аккаунта
                </h1>
                {settings.content.hidePodcastsAndAudiobooks && (
                  <span
                    className="flex items-center gap-1.5 border px-2 py-0.5 text-[11px]"
                    style={{
                      borderColor: "var(--av-border)",
                      borderRadius: "var(--av-radius)",
                      color: "var(--av-text-muted)",
                    }}
                  >
                    <EyeOff className="h-3 w-3" />
                    Подкасты и книги скрыты
                  </span>
                )}
              </header>
              <AuthGate />
            </div>
          ) : section === "home" ? (
            <div className="space-y-6">
              <header
                className="flex items-center justify-between gap-4 border-b pb-3"
                style={{ borderColor: "var(--av-border)" }}
              >
                <h1 className="text-[18px] font-semibold tracking-tight">
                  Главная
                </h1>
                <button
                  type="button"
                  onClick={() => {
                    setSection("wave");
                    music.loadWave();
                  }}
                  className="av-btn-primary"
                >
                  <Radio className="h-3.5 w-3.5" />
                  <span>Запустить Мою волну</span>
                </button>
              </header>

              {music.playlists.length > 0 && (
                <section>
                  <h2 className="mb-2.5 text-[13px] font-semibold">Плейлисты</h2>
                  <div className="grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-5">
                    {music.playlists.slice(0, 5).map((pl) => (
                      <MediaCard
                        key={pl.id}
                        coverUrl={pl.coverUrl}
                        title={pl.title}
                        subtitle={`${pl.trackCount} треков`}
                        onClick={() => {
                          setSection("playlists");
                          music.openPlaylist(pl);
                        }}
                      />
                    ))}
                  </div>
                </section>
              )}

              <section>
                <h2 className="mb-2.5 text-[13px] font-semibold">
                  Любимые треки
                </h2>
                {music.loading && music.likedTracks.length === 0 ? (
                  <TrackTableSkeleton rows={6} />
                ) : (
                  <TrackTable
                    tracks={music.likedTracks.slice(0, 15)}
                    selectedId={music.selectedTrack?.id}
                    onSelect={(t) =>
                      music.playTrack(t, music.likedTracks, "list")
                    }
                    onToggleLike={music.toggleLike}
                    onAddToPlaylist={setPlaylistModalTrack}
                    onStartWave={startWaveFromTrack}
                    onDownload={music.downloadTrack}
                    downloadedIds={downloadedIds}
                    downloadingIds={downloadingIds}
                    emptyTitle="Пока нет любимых треков"
                    emptyDescription="Отмечайте понравившиеся треки сердечком — они появятся здесь."
                  />
                )}
              </section>
            </div>
          ) : section === "wave" ? (
            <div className="space-y-4">
              <header
                className="flex flex-wrap items-center justify-between gap-2 border-b pb-3"
                style={{ borderColor: "var(--av-border)" }}
              >
                <div className="min-w-0">
                  <h1 className="text-[18px] font-semibold tracking-tight">
                    {music.waveSeedLabel ? "Волна по треку" : "Моя волна"}
                  </h1>
                  {music.waveSeedLabel && (
                    <div
                      className="mt-0.5 truncate text-[11.5px]"
                      style={{ color: "var(--av-text-muted)" }}
                    >
                      {music.waveSeedLabel}
                    </div>
                  )}
                </div>
                <div className="flex flex-wrap items-center gap-2">
                  {music.waveSeedLabel ? (
                    <button
                      type="button"
                      onClick={() => music.resetToPersonalWave()}
                      className="av-btn"
                    >
                      К Моей волне
                    </button>
                  ) : (
                    <>
                      <select
                        aria-label="Настроение волны"
                        value={music.waveSettings.mood ?? "all"}
                        onChange={(e) =>
                          music.loadWave(
                            { ...music.waveSettings, mood: e.target.value },
                            true
                          )
                        }
                        className="av-select"
                      >
                        <option value="all">Настроение: Любое</option>
                        <option value="active">Бодрое</option>
                        <option value="fun">Весёлое</option>
                        <option value="calm">Спокойное</option>
                        <option value="sad">Грустное</option>
                      </select>
                      <select
                        aria-label="Характер волны"
                        value={music.waveSettings.character ?? "default"}
                        onChange={(e) =>
                          music.loadWave(
                            {
                              ...music.waveSettings,
                              character: e.target.value,
                            },
                            true
                          )
                        }
                        className="av-select"
                      >
                        <option value="default">Характер: Обычный</option>
                        <option value="favorite">Любимое</option>
                        <option value="discover">Незнакомое</option>
                        <option value="popular">Популярное</option>
                      </select>
                    </>
                  )}
                  <button
                    type="button"
                    disabled={music.loading}
                    onClick={() => music.loadWave(music.waveSettings, false)}
                    className="av-btn"
                  >
                    <RefreshCw
                      className={`h-3.5 w-3.5 ${
                        music.loading ? "animate-spin" : ""
                      }`}
                    />
                    <span>Обновить</span>
                  </button>
                </div>
              </header>
              {music.loading && !music.waveSession ? (
                <TrackTableSkeleton rows={8} />
              ) : (
                <>
                  <TrackTable
                    tracks={music.waveSession?.tracks ?? []}
                    selectedId={music.selectedTrack?.id}
                    onSelect={(t) =>
                      music.playTrack(
                        t,
                        music.waveSession?.tracks ?? [],
                        "wave"
                      )
                    }
                    onToggleLike={music.toggleLike}
                    onAddToPlaylist={setPlaylistModalTrack}
                    onStartWave={startWaveFromTrack}
                    onDownload={music.downloadTrack}
                    downloadedIds={downloadedIds}
                    downloadingIds={downloadingIds}
                    emptyTitle="Волна пуста"
                    emptyDescription="Нажмите «Обновить», чтобы загрузить свежую подборку треков."
                  />
                  {(music.waveSession?.tracks.length ?? 0) > 0 && (
                    <div className="flex justify-center pt-1">
                      <button
                        type="button"
                        disabled={music.waveLoadingMore}
                        onClick={() => music.loadMoreWave()}
                        className="av-btn"
                      >
                        {music.waveLoadingMore ? (
                          <Loader2 className="h-3.5 w-3.5 animate-spin" />
                        ) : (
                          <Plus className="h-3.5 w-3.5" />
                        )}
                        <span>Загрузить ещё</span>
                      </button>
                    </div>
                  )}
                </>
              )}
            </div>
          ) : section === "search" ? (
            <div className="space-y-5">
              <header
                className="flex flex-col gap-2.5 border-b pb-3"
                style={{ borderColor: "var(--av-border)" }}
              >
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="relative w-full max-w-[460px]">
                    <Search
                      className="pointer-events-none absolute top-1/2 left-2.5 h-3.5 w-3.5 -translate-y-1/2"
                      style={{ color: "var(--av-text-subtle)" }}
                    />
                    <input
                      type="text"
                      autoFocus
                      value={music.searchQuery}
                      onChange={(e) => music.setSearchQuery(e.target.value)}
                      placeholder={
                        music.searchProvider === "yandex"
                          ? "Треки, альбомы, исполнители, плейлисты..."
                          : `Поиск треков в ${
                              music.searchProvider === "youtube"
                                ? "YouTube Music"
                                : "SoundCloud"
                            }...`
                      }
                      aria-label="Поиск музыки"
                      className="av-input w-full pr-8 pl-8"
                    />
                    {music.searchQuery && (
                      <button
                        type="button"
                        aria-label="Очистить поиск"
                        onClick={() => music.setSearchQuery("")}
                        className="av-icon-btn absolute top-1/2 right-1.5 h-5 w-5 -translate-y-1/2"
                      >
                        <X className="h-3 w-3" />
                      </button>
                    )}
                  </div>
                  <div className="flex items-center gap-1">
                    {(
                      [
                        { id: "yandex", label: "Яндекс Музыка" },
                        { id: "youtube", label: "YouTube Music (эксп.)" },
                        { id: "soundcloud", label: "SoundCloud (эксп.)" },
                      ] as const
                    ).map((src) => {
                      const active = music.searchProvider === src.id;
                      return (
                        <button
                          key={src.id}
                          type="button"
                          onClick={() => music.setSearchProvider(src.id)}
                          className="cursor-pointer border px-2.5 py-1 text-[11.5px] font-medium transition-colors"
                          style={{
                            borderRadius: "var(--av-radius)",
                            borderColor: active
                              ? "var(--av-accent)"
                              : "var(--av-border)",
                            background: active
                              ? "var(--av-accent-soft)"
                              : "transparent",
                            color: active
                              ? "var(--av-accent)"
                              : "var(--av-text-muted)",
                          }}
                        >
                          {src.label}
                        </button>
                      );
                    })}
                  </div>
                </div>
                <div
                  className="text-[11px]"
                  style={{ color: "var(--av-text-subtle)" }}
                >
                  Основной поиск — Яндекс Музыка. YouTube Music и SoundCloud
                  работают в экспериментальном режиме (поиск треков).
                </div>
              </header>

              {music.searchProvider === "yandex" && !music.account ? (
                <AuthGate />
              ) : music.searchError ? (
                <EmptyState
                  icon={<Search className="h-4 w-4" />}
                  title="Ошибка поиска"
                  description={music.searchError}
                />
              ) : !music.searchQuery.trim() ? (
                <EmptyState
                  icon={<Search className="h-4 w-4" />}
                  title={
                    music.searchProvider === "yandex"
                      ? "Поиск по Яндекс Музыке"
                      : music.searchProvider === "youtube"
                      ? "Поиск по YouTube Music (эксп.)"
                      : "Поиск по SoundCloud (эксп.)"
                  }
                  description="Введите название трека, альбома или имя исполнителя — результаты появятся автоматически."
                />
              ) : music.loading ? (
                <TrackTableSkeleton rows={6} />
              ) : !hasSearchResults ? (
                <EmptyState
                  icon={<Search className="h-4 w-4" />}
                  title="Ничего не найдено"
                  description={`По запросу «${music.searchQuery}» нет совпадений. Попробуйте изменить формулировку.`}
                  action={
                    <button
                      type="button"
                      onClick={() => music.setSearchQuery("")}
                      className="av-btn"
                    >
                      Очистить запрос
                    </button>
                  }
                />
              ) : (
                <div className="space-y-6">
                  {music.searchResult && music.searchResult.tracks.length > 0 && (
                    <section>
                      <h2 className="mb-2.5 text-[13px] font-semibold">Треки</h2>
                      <TrackTable
                        tracks={music.searchResult.tracks}
                        selectedId={music.selectedTrack?.id}
                        onSelect={(t) =>
                          music.playTrack(
                            t,
                            music.searchResult?.tracks ?? [],
                            "list"
                          )
                        }
                        onToggleLike={music.toggleLike}
                        onAddToPlaylist={setPlaylistModalTrack}
                        onDownload={music.downloadTrack}
                        onOpenArtist={goToArtist}
                        onOpenAlbum={goToAlbum}
                        downloadedIds={downloadedIds}
                        downloadingIds={downloadingIds}
                      />
                    </section>
                  )}

                  {music.searchResult && music.searchResult.albums.length > 0 && (
                    <section>
                      <h2 className="mb-2.5 text-[13px] font-semibold">
                        Альбомы
                      </h2>
                      <div className="grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-5">
                        {music.searchResult.albums.slice(0, 5).map((al) => (
                          <MediaCard
                            key={al.id}
                            coverUrl={al.coverUrl}
                            title={al.title}
                            subtitle={[
                              al.artists.map((a) => a.name).join(", "),
                              al.year,
                            ]
                              .filter(Boolean)
                              .join(" · ")}
                            onClick={() => {
                              setSection("albums");
                              music.openAlbum(al.id);
                            }}
                          />
                        ))}
                      </div>
                    </section>
                  )}

                  {music.searchResult &&
                    music.searchResult.artists.length > 0 && (
                      <section>
                        <h2 className="mb-2.5 text-[13px] font-semibold">
                          Исполнители
                        </h2>
                        <div className="grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-5">
                          {music.searchResult.artists.slice(0, 5).map((ar) => (
                            <MediaCard
                              key={ar.id}
                              coverUrl={ar.coverUrl}
                              title={ar.name}
                              subtitle="Исполнитель"
                              onClick={() => goToArtist(ar.id)}
                            />
                          ))}
                        </div>
                      </section>
                    )}

                  {music.searchResult &&
                    music.searchResult.playlists.length > 0 && (
                      <section>
                        <h2 className="mb-2.5 text-[13px] font-semibold">
                          Плейлисты
                        </h2>
                        <div className="grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-5">
                          {music.searchResult.playlists.slice(0, 5).map((pl) => (
                            <MediaCard
                              key={pl.id}
                              coverUrl={pl.coverUrl}
                              title={pl.title}
                              subtitle={`${pl.trackCount} треков`}
                              onClick={() => {
                                setSection("playlists");
                                music.openPlaylist(pl);
                              }}
                            />
                          ))}
                        </div>
                      </section>
                    )}
                </div>
              )}
            </div>
          ) : section === "likes" ? (
            <div className="space-y-4">
              <header
                className="flex items-center justify-between border-b pb-3"
                style={{ borderColor: "var(--av-border)" }}
              >
                <h1 className="text-[18px] font-semibold tracking-tight">
                  Любимые треки{" "}
                  <span
                    className="ml-1 text-[13px] font-normal tabular-nums"
                    style={{ color: "var(--av-text-subtle)" }}
                  >
                    {music.likedTracks.length}
                  </span>
                </h1>
              </header>
              {music.loading && music.likedTracks.length === 0 ? (
                <TrackTableSkeleton rows={10} />
              ) : (
                <TrackTable
                  tracks={music.likedTracks}
                  selectedId={music.selectedTrack?.id}
                  onSelect={(t) =>
                    music.playTrack(t, music.likedTracks, "list")
                  }
                  onToggleLike={music.toggleLike}
                  onAddToPlaylist={setPlaylistModalTrack}
                  onDownload={music.downloadTrack}
                  downloadedIds={downloadedIds}
                  downloadingIds={downloadingIds}
                  emptyTitle="Любимых треков пока нет"
                  emptyDescription="Нажимайте на сердечко рядом с любым треком, чтобы сохранить его здесь."
                />
              )}
            </div>
          ) : section === "playlists" ? (
            <div className="space-y-4">
              {music.activePlaylist ? (
                <>
                  <header
                    className="flex flex-wrap items-center justify-between gap-2 border-b pb-3"
                    style={{ borderColor: "var(--av-border)" }}
                  >
                    <div className="flex min-w-0 items-center gap-3">
                      <button
                        type="button"
                        aria-label="Назад к плейлистам"
                        onClick={() => {
                          setRenamingPlaylist(false);
                          setConfirmDeletePlaylistId(null);
                          music.closePlaylist();
                        }}
                        className="av-btn h-8 w-8 shrink-0 p-0"
                      >
                        <ArrowLeft className="h-3.5 w-3.5" />
                      </button>
                      {renamingPlaylist ? (
                        <form
                          onSubmit={async (e) => {
                            e.preventDefault();
                            if (
                              music.activePlaylist &&
                              renamePlaylistValue.trim()
                            ) {
                              await music.renamePlaylist(
                                music.activePlaylist.id,
                                renamePlaylistValue
                              );
                            }
                            setRenamingPlaylist(false);
                          }}
                          className="flex items-center gap-1.5"
                        >
                          <input
                            type="text"
                            autoFocus
                            value={renamePlaylistValue}
                            onChange={(e) =>
                              setRenamePlaylistValue(e.target.value)
                            }
                            className="av-input h-8 w-56"
                          />
                          <button type="submit" className="av-btn-primary h-8">
                            Сохранить
                          </button>
                          <button
                            type="button"
                            onClick={() => setRenamingPlaylist(false)}
                            className="av-btn h-8"
                          >
                            Отмена
                          </button>
                        </form>
                      ) : (
                        <h1 className="truncate text-[18px] font-semibold tracking-tight">
                          {music.activePlaylist.title}
                        </h1>
                      )}
                    </div>
                    <div className="flex flex-wrap items-center gap-1.5">
                      {music.activePlaylistTracks.length > 0 && (
                        <button
                          type="button"
                          onClick={() =>
                            music.playTrack(
                              music.activePlaylistTracks[0],
                              music.activePlaylistTracks,
                              "list"
                            )
                          }
                          className="av-btn-primary h-8"
                        >
                          <Play className="h-3.5 w-3.5" />
                          <span>Играть</span>
                        </button>
                      )}
                      <button
                        type="button"
                        onClick={() => {
                          if (!music.activePlaylist) return;
                          setRenamePlaylistValue(music.activePlaylist.title);
                          setRenamingPlaylist(true);
                        }}
                        className="av-btn h-8"
                        title="Переименовать"
                      >
                        <Pencil className="h-3.5 w-3.5" />
                      </button>
                      <button
                        type="button"
                        onClick={() => {
                          if (!music.activePlaylist) return;
                          const nextVis =
                            music.activePlaylist.visibility === "private"
                              ? "public"
                              : "private";
                          music.setPlaylistVisibility(
                            music.activePlaylist.id,
                            nextVis
                          );
                        }}
                        className="av-btn h-8"
                        title={
                          music.activePlaylist.visibility === "private"
                            ? "Приватный (нажмите, чтобы открыть)"
                            : "Публичный (нажмите, чтобы скрыть)"
                        }
                      >
                        {music.activePlaylist.visibility === "private" ? (
                          <Lock className="h-3.5 w-3.5" />
                        ) : (
                          <Globe className="h-3.5 w-3.5" />
                        )}
                      </button>
                      {confirmDeletePlaylistId === music.activePlaylist.id ? (
                        <div className="flex items-center gap-1">
                          <button
                            type="button"
                            onClick={async () => {
                              if (music.activePlaylist) {
                                await music.deletePlaylist(
                                  music.activePlaylist.id
                                );
                              }
                              setConfirmDeletePlaylistId(null);
                            }}
                            className="av-btn h-8 px-2.5 text-[11.5px]"
                            style={{
                              borderColor: "var(--av-danger)",
                              color: "var(--av-danger)",
                            }}
                          >
                            Удалить?
                          </button>
                          <button
                            type="button"
                            onClick={() => setConfirmDeletePlaylistId(null)}
                            className="av-btn h-8 px-2 text-[11.5px]"
                          >
                            Нет
                          </button>
                        </div>
                      ) : (
                        <button
                          type="button"
                          onClick={() =>
                            setConfirmDeletePlaylistId(
                              music.activePlaylist!.id
                            )
                          }
                          className="av-btn h-8"
                          title="Удалить плейлист"
                        >
                          <Trash2 className="h-3.5 w-3.5" />
                        </button>
                      )}
                    </div>
                  </header>
                  {music.loading && music.activePlaylistTracks.length === 0 ? (
                    <TrackTableSkeleton rows={8} />
                  ) : (
                    <TrackTable
                      tracks={music.activePlaylistTracks}
                      selectedId={music.selectedTrack?.id}
                      onSelect={(t) =>
                        music.playTrack(t, music.activePlaylistTracks, "list")
                      }
                      onToggleLike={music.toggleLike}
                      onAddToPlaylist={setPlaylistModalTrack}
                      onDownload={music.downloadTrack}
                      onOpenArtist={goToArtist}
                      onOpenAlbum={goToAlbum}
                      onMoveUp={(idx) =>
                        music.activePlaylist &&
                        music.movePlaylistTrack(
                          music.activePlaylist.id,
                          idx,
                          idx - 1
                        )
                      }
                      onMoveDown={(idx) =>
                        music.activePlaylist &&
                        music.movePlaylistTrack(
                          music.activePlaylist.id,
                          idx,
                          idx + 1
                        )
                      }
                      onRemove={(t) =>
                        music.activePlaylist &&
                        music.removeTrackFromPlaylist(
                          music.activePlaylist.id,
                          t.id
                        )
                      }
                      removeLabel="Удалить из плейлиста"
                      downloadedIds={downloadedIds}
                      downloadingIds={downloadingIds}
                    />
                  )}
                </>
              ) : (
                <>
                  <header
                    className="flex flex-wrap items-center justify-between gap-2 border-b pb-3"
                    style={{ borderColor: "var(--av-border)" }}
                  >
                    <h1 className="text-[18px] font-semibold tracking-tight">
                      Плейлисты
                    </h1>
                    {creatingPlaylist ? (
                      <form
                        onSubmit={async (e) => {
                          e.preventDefault();
                          if (createPlaylistValue.trim()) {
                            await music.createPlaylist(createPlaylistValue);
                          }
                          setCreatePlaylistValue("");
                          setCreatingPlaylist(false);
                        }}
                        className="flex items-center gap-1.5"
                      >
                        <input
                          type="text"
                          autoFocus
                          placeholder="Название плейлиста"
                          value={createPlaylistValue}
                          onChange={(e) =>
                            setCreatePlaylistValue(e.target.value)
                          }
                          className="av-input h-8 w-52"
                        />
                        <button type="submit" className="av-btn-primary h-8">
                          Создать
                        </button>
                        <button
                          type="button"
                          onClick={() => setCreatingPlaylist(false)}
                          className="av-btn h-8"
                        >
                          Отмена
                        </button>
                      </form>
                    ) : (
                      <button
                        type="button"
                        onClick={() => setCreatingPlaylist(true)}
                        className="av-btn-primary h-8"
                      >
                        <Plus className="h-3.5 w-3.5" />
                        <span>Создать плейлист</span>
                      </button>
                    )}
                  </header>
                  {music.playlists.length === 0 ? (
                    <EmptyState
                      icon={<ListMusic className="h-4 w-4" />}
                      title="Плейлисты не найдены"
                      description="Нажмите «Создать плейлист», чтобы добавить первый плейлист."
                    />
                  ) : (
                    <div className="grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-5">
                      {music.playlists.map((pl) => (
                        <MediaCard
                          key={pl.id}
                          coverUrl={pl.coverUrl}
                          title={pl.title}
                          subtitle={`${pl.trackCount} треков`}
                          onClick={() => music.openPlaylist(pl)}
                        />
                      ))}
                    </div>
                  )}
                </>
              )}
            </div>
          ) : section === "albums" ? (
            <div className="space-y-4">
              {music.activeAlbum ? (
                <>
                  <header
                    className="flex flex-wrap items-center gap-4 border-b pb-4"
                    style={{ borderColor: "var(--av-border)" }}
                  >
                    <button
                      type="button"
                      aria-label="Назад к альбомам"
                      onClick={music.closeAlbum}
                      className="av-btn h-8 w-8 shrink-0 p-0"
                    >
                      <ArrowLeft className="h-3.5 w-3.5" />
                    </button>
                    <CoverThumb
                      src={music.activeAlbum.album.coverUrl}
                      alt={music.activeAlbum.album.title}
                      sizeClass="h-14 w-14"
                      iconSizeClass="h-6 w-6"
                    />
                    <div className="min-w-0 flex-1">
                      <h1 className="truncate text-[18px] font-semibold tracking-tight">
                        {music.activeAlbum.album.title}
                      </h1>
                      <div
                        className="mt-0.5 flex flex-wrap items-center gap-x-2 gap-y-1 text-[12px]"
                        style={{ color: "var(--av-text-muted)" }}
                      >
                        {music.activeAlbum.album.artists.map((ar, idx) => (
                          <span key={ar.id}>
                            {idx > 0 && ", "}
                            <button
                              type="button"
                              onClick={() => goToArtist(ar.id)}
                              className="cursor-pointer hover:underline"
                            >
                              {ar.name}
                            </button>
                          </span>
                        ))}
                        {music.activeAlbum.album.year && (
                          <span>· {music.activeAlbum.album.year}</span>
                        )}
                      </div>
                      {music.activeAlbum.album.labels &&
                        music.activeAlbum.album.labels.length > 0 && (
                          <div className="mt-1.5 flex flex-wrap gap-1.5">
                            {music.activeAlbum.album.labels.map((lbl) => (
                              <button
                                key={lbl.id}
                                type="button"
                                onClick={() => goToLabel(lbl)}
                                className="inline-flex cursor-pointer items-center gap-1 border px-2 py-0.5 text-[10.5px] transition-colors hover:bg-[var(--av-hover)]"
                                style={{
                                  borderColor: "var(--av-border-strong)",
                                  borderRadius: "var(--av-radius)",
                                  color: "var(--av-text-muted)",
                                }}
                              >
                                <Tag className="h-2.5 w-2.5" />
                                <span>{lbl.name}</span>
                              </button>
                            ))}
                          </div>
                        )}
                    </div>
                    {music.activeAlbum.tracks.length > 0 && (
                      <button
                        type="button"
                        onClick={() =>
                          music.playTrack(
                            music.activeAlbum!.tracks[0],
                            music.activeAlbum!.tracks,
                            "list"
                          )
                        }
                        className="av-btn-primary h-8"
                      >
                        <Play className="h-3.5 w-3.5" />
                        <span>Играть</span>
                      </button>
                    )}
                  </header>
                  <TrackTable
                    tracks={music.activeAlbum.tracks}
                    selectedId={music.selectedTrack?.id}
                    onSelect={(t) =>
                      music.playTrack(t, music.activeAlbum?.tracks ?? [], "list")
                    }
                    onToggleLike={music.toggleLike}
                    onAddToPlaylist={setPlaylistModalTrack}
                    onStartWave={startWaveFromTrack}
                    onDownload={music.downloadTrack}
                    onOpenArtist={goToArtist}
                    onOpenAlbum={goToAlbum}
                    downloadedIds={downloadedIds}
                    downloadingIds={downloadingIds}
                  />
                </>
              ) : (
                <>
                  <header
                    className="border-b pb-3"
                    style={{ borderColor: "var(--av-border)" }}
                  >
                    <h1 className="text-[18px] font-semibold tracking-tight">
                      Альбомы
                    </h1>
                  </header>
                  {music.likedAlbums.length === 0 ? (
                    <EmptyState
                      icon={<Disc3 className="h-4 w-4" />}
                      title="Нет сохранённых альбомов"
                      description="Добавленные альбомы появятся в этом разделе."
                    />
                  ) : (
                    <div className="grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-5">
                      {music.likedAlbums.map((al) => (
                        <MediaCard
                          key={al.id}
                          coverUrl={al.coverUrl}
                          title={al.title}
                          subtitle={[
                            al.artists.map((a) => a.name).join(", "),
                            al.year,
                          ]
                            .filter(Boolean)
                            .join(" · ")}
                          onClick={() => music.openAlbum(al.id)}
                        />
                      ))}
                    </div>
                  )}
                </>
              )}
            </div>
          ) : section === "artists" ? (
            <div className="space-y-4">
              {music.activeArtist ? (
                <>
                  <header
                    className="flex flex-wrap items-center gap-4 border-b pb-4"
                    style={{ borderColor: "var(--av-border)" }}
                  >
                    <button
                      type="button"
                      aria-label="Назад к исполнителям"
                      onClick={music.closeArtist}
                      className="av-btn h-8 w-8 shrink-0 p-0"
                    >
                      <ArrowLeft className="h-3.5 w-3.5" />
                    </button>
                    <CoverThumb
                      src={music.activeArtist.artist.coverUrl}
                      alt={music.activeArtist.artist.name}
                      sizeClass="h-14 w-14"
                      iconSizeClass="h-6 w-6"
                    />
                    <div className="min-w-0 flex-1">
                      <h1 className="truncate text-[18px] font-semibold tracking-tight">
                        {music.activeArtist.artist.name}
                      </h1>
                      <div
                        className="mt-0.5 text-[11.5px]"
                        style={{ color: "var(--av-text-muted)" }}
                      >
                        Исполнитель
                      </div>
                    </div>
                    {music.activeArtist.tracks.length > 0 && (
                      <button
                        type="button"
                        onClick={() =>
                          music.playTrack(
                            music.activeArtist!.tracks[0],
                            music.activeArtist!.tracks,
                            "list"
                          )
                        }
                        className="av-btn-primary h-8"
                      >
                        <Play className="h-3.5 w-3.5" />
                        <span>Играть</span>
                      </button>
                    )}
                  </header>
                  {music.activeArtist.tracks.length > 0 && (
                    <section>
                      <h2 className="mb-2.5 text-[13px] font-semibold">
                        Популярные треки
                      </h2>
                      <TrackTable
                        tracks={music.activeArtist.tracks}
                        selectedId={music.selectedTrack?.id}
                        onSelect={(t) =>
                          music.playTrack(
                            t,
                            music.activeArtist!.tracks,
                            "list"
                          )
                        }
                        onToggleLike={music.toggleLike}
                        onAddToPlaylist={setPlaylistModalTrack}
                        onStartWave={startWaveFromTrack}
                        onDownload={music.downloadTrack}
                        onOpenArtist={goToArtist}
                        onOpenAlbum={goToAlbum}
                        downloadedIds={downloadedIds}
                        downloadingIds={downloadingIds}
                      />
                    </section>
                  )}
                  {music.activeArtist.albums.length > 0 && (
                    <section>
                      <h2 className="mb-2.5 text-[13px] font-semibold">
                        Альбомы
                      </h2>
                      <div className="grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-5">
                        {music.activeArtist.albums.map((al) => (
                          <MediaCard
                            key={al.id}
                            coverUrl={al.coverUrl}
                            title={al.title}
                            subtitle={al.year ? String(al.year) : "Альбом"}
                            onClick={() => goToAlbum(al.id)}
                          />
                        ))}
                      </div>
                    </section>
                  )}
                </>
              ) : (
                <>
                  <header
                    className="border-b pb-3"
                    style={{ borderColor: "var(--av-border)" }}
                  >
                    <h1 className="text-[18px] font-semibold tracking-tight">
                      Исполнители
                    </h1>
                  </header>
                  {music.likedArtists.length === 0 ? (
                    <EmptyState
                      icon={<Users className="h-4 w-4" />}
                      title="Нет любимых исполнителей"
                      description="Отмечайте исполнителей в Яндекс Музыке, чтобы видеть их здесь."
                    />
                  ) : (
                    <div className="grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-5">
                      {music.likedArtists.map((ar) => (
                        <MediaCard
                          key={ar.id}
                          coverUrl={ar.coverUrl}
                          title={ar.name}
                          subtitle="Исполнитель"
                          onClick={() => goToArtist(ar.id)}
                        />
                      ))}
                    </div>
                  )}
                </>
              )}
            </div>
          ) : section === "label" ? (
            <div className="space-y-4">
              <header
                className="flex items-center gap-3 border-b pb-3"
                style={{ borderColor: "var(--av-border)" }}
              >
                <button
                  type="button"
                  aria-label="Назад"
                  onClick={() => setSection("albums")}
                  className="av-btn h-8 w-8 shrink-0 p-0"
                >
                  <ArrowLeft className="h-3.5 w-3.5" />
                </button>
                <div>
                  <h1 className="text-[18px] font-semibold tracking-tight">
                    {music.activeLabel?.label.name ?? "Лейбл"}
                  </h1>
                  <div
                    className="text-[11px]"
                    style={{ color: "var(--av-text-muted)" }}
                  >
                    Лейбл
                  </div>
                </div>
              </header>
              {music.loading && !music.activeLabel ? (
                <TrackTableSkeleton rows={6} />
              ) : (
                <>
                  {music.activeLabel && music.activeLabel.albums.length > 0 && (
                    <section>
                      <h2 className="mb-2.5 text-[13px] font-semibold">
                        Релизы
                      </h2>
                      <div className="grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-5">
                        {music.activeLabel.albums.map((al) => (
                          <MediaCard
                            key={al.id}
                            coverUrl={al.coverUrl}
                            title={al.title}
                            subtitle={[
                              al.artists.map((a) => a.name).join(", "),
                              al.year,
                            ]
                              .filter(Boolean)
                              .join(" · ")}
                            onClick={() => goToAlbum(al.id)}
                          />
                        ))}
                      </div>
                    </section>
                  )}
                  {music.activeLabel &&
                    music.activeLabel.artists.length > 0 && (
                      <section>
                        <h2 className="mb-2.5 text-[13px] font-semibold">
                          Исполнители лейбла
                        </h2>
                        <div className="grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-5">
                          {music.activeLabel.artists.map((ar) => (
                            <MediaCard
                              key={ar.id}
                              coverUrl={ar.coverUrl}
                              title={ar.name}
                              subtitle="Исполнитель"
                              onClick={() => goToArtist(ar.id)}
                            />
                          ))}
                        </div>
                      </section>
                    )}
                </>
              )}
            </div>
          ) : (
            <div className="space-y-4">
              <header
                className="flex items-center justify-between border-b pb-3"
                style={{ borderColor: "var(--av-border)" }}
              >
                <h1 className="text-[18px] font-semibold tracking-tight">
                  Загрузки{" "}
                  <span
                    className="ml-1 text-[13px] font-normal tabular-nums"
                    style={{ color: "var(--av-text-subtle)" }}
                  >
                    {music.downloads.length} · {totalDownloadMb} МБ
                  </span>
                </h1>
              </header>
              {music.downloads.length === 0 ? (
                <EmptyState
                  icon={<Download className="h-4 w-4" />}
                  title="Нет скачанных треков"
                  description="Нажимайте на иконку скачивания в любой строке трека — он сохранится локально и будет играть без интернета."
                />
              ) : (
                <TrackTable
                  tracks={music.downloads.map((d) => d.track)}
                  selectedId={music.selectedTrack?.id}
                  onSelect={(t) =>
                    music.playTrack(
                      t,
                      music.downloads.map((d) => d.track),
                      "list"
                    )
                  }
                  onToggleLike={music.toggleLike}
                  onAddToPlaylist={
                    music.account ? setPlaylistModalTrack : undefined
                  }
                  onRemove={(t) => music.removeDownload(t.id)}
                  removeLabel="Удалить с диска"
                  downloadedIds={downloadedIds}
                  downloadingIds={downloadingIds}
                />
              )}
            </div>
          )}
        </main>

        {/* Lyrics right drawer */}
        {music.lyricsOpen && (
          <aside
            className="flex w-[290px] shrink-0 flex-col border-l"
            style={{
              background: "var(--av-sidebar)",
              borderColor: "var(--av-border)",
            }}
            aria-label="Текст песни"
          >
            <div
              className="flex items-start justify-between gap-2 border-b px-3.5 py-2.5"
              style={{ borderColor: "var(--av-border)" }}
            >
              <div className="min-w-0">
                <div className="text-[12px] font-semibold">Текст песни</div>
                {music.selectedTrack && (
                  <div
                    className="mt-0.5 truncate text-[11px]"
                    style={{ color: "var(--av-text-muted)" }}
                  >
                    {music.selectedTrack.title} ·{" "}
                    {artistsLabel(music.selectedTrack)}
                  </div>
                )}
              </div>
              <div className="flex shrink-0 items-center gap-0.5">
                <button
                  type="button"
                  aria-label="Текст на весь экран"
                  title="На весь экран"
                  onClick={() => {
                    setLyricsFullscreen(true);
                    if (music.selectedTrack && !music.selectedLyrics) {
                      music.loadLyricsForCurrent();
                    }
                  }}
                  className="av-icon-btn h-6 w-6"
                >
                  <Maximize2 className="h-3.5 w-3.5" />
                </button>
                <button
                  type="button"
                  aria-label="Закрыть текст песни"
                  onClick={() => music.setLyricsOpen(false)}
                  className="av-icon-btn h-6 w-6"
                >
                  <X className="h-3.5 w-3.5" />
                </button>
              </div>
            </div>
            <div className="flex-1 overflow-y-auto p-3.5 text-[12.5px] leading-[1.65]">
              {!music.selectedTrack ? (
                <div style={{ color: "var(--av-text-muted)" }}>
                  Выберите трек в списке, чтобы увидеть его текст.
                </div>
              ) : music.lyricsLoading ? (
                <div style={{ color: "var(--av-text-muted)" }}>
                  Загрузка текста...
                </div>
              ) : !music.selectedLyrics ? (
                <div style={{ color: "var(--av-text-muted)" }}>
                  Текст для этого трека недоступен.
                </div>
              ) : music.selectedLyrics.synced ? (
                <div className="space-y-1">
                  {music.selectedLyrics.lines.map((line, i) => {
                    const active = i === activeLyricIdx;
                    return (
                      <button
                        key={i}
                        ref={active ? activeLyricRef : null}
                        type="button"
                        onClick={() => music.seek(line.timeMs)}
                        className="flex w-full cursor-pointer gap-2 rounded-sm px-1.5 py-1 text-left transition-colors hover:bg-[var(--av-hover)]"
                        style={{
                          background: active
                            ? "var(--av-accent-soft)"
                            : "transparent",
                          color: active
                            ? "var(--av-text)"
                            : "var(--av-text-muted)",
                          fontWeight: active ? 600 : 400,
                        }}
                      >
                        <span
                          className="w-8 shrink-0 pt-0.5 tabular-nums text-[10.5px]"
                          style={{
                            color: active
                              ? "var(--av-accent)"
                              : "var(--av-text-subtle)",
                          }}
                        >
                          {formatDuration(line.timeMs)}
                        </span>
                        <span>{line.text || "♪"}</span>
                      </button>
                    );
                  })}
                </div>
              ) : (
                <pre className="whitespace-pre-wrap font-sans">
                  {music.selectedLyrics.plain}
                </pre>
              )}
            </div>
          </aside>
        )}
        {/* Queue right drawer */}
        {music.queueOpen && (
          <aside
            className="flex w-[290px] shrink-0 flex-col border-l"
            style={{
              background: "var(--av-sidebar)",
              borderColor: "var(--av-border)",
            }}
            aria-label="Очередь воспроизведения"
          >
            <div
              className="flex items-center justify-between gap-2 border-b px-3.5 py-2.5"
              style={{ borderColor: "var(--av-border)" }}
            >
              <div>
                <div className="text-[12px] font-semibold">Очередь</div>
                <div
                  className="text-[10.5px] tabular-nums"
                  style={{ color: "var(--av-text-muted)" }}
                >
                  {music.queue.length} треков
                </div>
              </div>
              <button
                type="button"
                aria-label="Закрыть очередь"
                onClick={() => music.setQueueOpen(false)}
                className="av-icon-btn h-6 w-6 shrink-0"
              >
                <X className="h-3.5 w-3.5" />
              </button>
            </div>
            <div className="flex-1 overflow-y-auto p-2">
              {music.queue.length === 0 ? (
                <div
                  className="p-2 text-[12px]"
                  style={{ color: "var(--av-text-muted)" }}
                >
                  Очередь пуста. Выберите трек для воспроизведения.
                </div>
              ) : (
                <div className="space-y-0.5">
                  {music.queue.map((t, i) => {
                    const active = i === music.queueIndex;
                    return (
                      <button
                        key={`${t.id}-q-${i}`}
                        type="button"
                        onClick={() =>
                          music.playTrack(t, music.queue, music.queueSource)
                        }
                        className="flex w-full cursor-pointer items-center gap-2.5 rounded-sm px-2 py-1.5 text-left transition-colors hover:bg-[var(--av-hover)]"
                        style={{
                          background: active
                            ? "var(--av-accent-soft)"
                            : "transparent",
                        }}
                      >
                        <CoverThumb
                          src={t.coverUrl}
                          alt={t.title}
                          sizeClass="h-7 w-7"
                        />
                        <div className="min-w-0 flex-1">
                          <div
                            className="truncate text-[12px] font-medium"
                            style={{
                              color: active
                                ? "var(--av-accent)"
                                : "var(--av-text)",
                            }}
                          >
                            {t.title}
                          </div>
                          <div
                            className="truncate text-[10.5px]"
                            style={{ color: "var(--av-text-muted)" }}
                          >
                            {artistsLabel(t)}
                          </div>
                        </div>
                        <span
                          className="shrink-0 text-[10.5px] tabular-nums"
                          style={{ color: "var(--av-text-subtle)" }}
                        >
                          {formatDuration(t.durationMs)}
                        </span>
                      </button>
                    );
                  })}
                </div>
              )}
            </div>
          </aside>
        )}
      </div>

      {/* Bottom player bar */}
      <footer
        className="flex h-[68px] shrink-0 select-none items-center justify-between border-t px-3.5"
        style={{
          background: "var(--av-player)",
          borderColor: "var(--av-border)",
        }}
      >
        <div className="flex w-[270px] min-w-0 items-center gap-2.5">
          <button
            type="button"
            disabled={
              !music.selectedTrack?.album ||
              music.selectedTrack.providerId !== "yandex"
            }
            onClick={() => {
              if (music.selectedTrack?.album) {
                goToAlbum(music.selectedTrack.album.id);
              }
            }}
            className="shrink-0 cursor-pointer disabled:cursor-default"
            title={
              music.selectedTrack?.album
                ? `Открыть альбом «${music.selectedTrack.album.title}»`
                : undefined
            }
          >
            <CoverThumb
              src={music.selectedTrack?.coverUrl}
              alt={music.selectedTrack?.title ?? ""}
              sizeClass="h-10 w-10"
              iconSizeClass="h-4 w-4"
            />
          </button>
          <div className="min-w-0 flex-1">
            <div className="truncate text-[12px] font-medium">
              {music.selectedTrack?.title ?? "Ничего не выбрано"}
            </div>
            <div
              className="flex items-center gap-1.5 truncate text-[11px]"
              style={{
                color: music.playbackError
                  ? "var(--av-danger)"
                  : "var(--av-text-muted)",
              }}
              title={music.playbackError ?? undefined}
            >
              <span className="truncate">
                {music.playbackError ? (
                  music.playbackError
                ) : music.selectedTrack &&
                  music.selectedTrack.providerId === "yandex" &&
                  music.selectedTrack.artists.length > 0 ? (
                  music.selectedTrack.artists.map((ar, idx) => (
                    <span key={`${ar.id}-${idx}`}>
                      {idx > 0 && ", "}
                      <button
                        type="button"
                        onClick={() => goToArtist(ar.id)}
                        className="cursor-pointer hover:underline"
                      >
                        {ar.name}
                      </button>
                    </span>
                  ))
                ) : music.selectedTrack ? (
                  artistsLabel(music.selectedTrack)
                ) : (
                  "Avero Music"
                )}
              </span>
              {music.selectedStream && !music.playbackError && (
                <span
                  className="shrink-0 border px-1 text-[9.5px] font-medium uppercase"
                  style={{
                    borderColor: "var(--av-border-strong)",
                    borderRadius: "2px",
                    color: "var(--av-accent)",
                  }}
                >
                  {music.selectedStream.codec}
                </span>
              )}
            </div>
          </div>
          {music.selectedTrack && (
            <div className="flex shrink-0 items-center gap-0.5">
              <button
                type="button"
                aria-label={
                  music.selectedTrack.liked
                    ? "Убрать из любимых"
                    : "Добавить в любимые"
                }
                onClick={() => music.toggleLike(music.selectedTrack!)}
                className="av-icon-btn h-7 w-7"
                style={{
                  color: music.selectedTrack.liked
                    ? "var(--av-accent)"
                    : "var(--av-text-subtle)",
                }}
              >
                <Heart
                  className="h-3.5 w-3.5"
                  fill={music.selectedTrack.liked ? "currentColor" : "none"}
                />
              </button>
              <button
                type="button"
                aria-label="Волна по этому треку"
                title="Волна по этому треку"
                onClick={() => startWaveFromTrack(music.selectedTrack!)}
                className="av-icon-btn h-7 w-7"
              >
                <Radio className="h-3.5 w-3.5" />
              </button>
            </div>
          )}
        </div>

        <div className="flex max-w-[460px] flex-1 flex-col items-center gap-1 px-4">
          <div className="flex items-center gap-1.5">
            <button
              type="button"
              onClick={music.toggleShuffle}
              aria-label="Перемешать"
              aria-pressed={music.shuffle}
              title="Перемешать"
              className="av-icon-btn h-7 w-7"
              style={{
                color: music.shuffle
                  ? "var(--av-accent)"
                  : "var(--av-text-muted)",
              }}
            >
              <Shuffle className="h-3.5 w-3.5" />
            </button>
            <button
              type="button"
              disabled={music.queue.length === 0}
              onClick={music.playPrev}
              aria-label="Предыдущий трек"
              title="Предыдущий трек"
              className="av-icon-btn h-7 w-7"
            >
              <SkipBack className="h-4 w-4" />
            </button>
            <button
              type="button"
              aria-label={music.isPlaying ? "Пауза" : "Воспроизвести"}
              onClick={music.togglePlayPause}
              className="mx-1 flex h-8 w-8 cursor-pointer items-center justify-center rounded-full text-white transition-transform active:scale-95"
              style={{ background: "var(--av-accent)" }}
              title="Воспроизвести / Пауза (Space)"
            >
              {music.isBuffering ? (
                <Loader2 className="h-3.5 w-3.5 animate-spin" />
              ) : music.isPlaying ? (
                <Pause className="h-3.5 w-3.5 fill-current" />
              ) : (
                <Play className="h-3.5 w-3.5 translate-x-[0.5px] fill-current" />
              )}
            </button>
            <button
              type="button"
              disabled={music.queue.length === 0}
              onClick={() => music.playNext(false)}
              aria-label="Следующий трек"
              title="Следующий трек"
              className="av-icon-btn h-7 w-7"
            >
              <SkipForward className="h-4 w-4" />
            </button>
            <button
              type="button"
              onClick={music.cycleRepeatMode}
              aria-label="Повтор"
              title={`Повтор: ${
                music.repeatMode === "off"
                  ? "Выкл"
                  : music.repeatMode === "all"
                  ? "Все"
                  : "Один трек"
              }`}
              className="av-icon-btn h-7 w-7"
              style={{
                color:
                  music.repeatMode !== "off"
                    ? "var(--av-accent)"
                    : "var(--av-text-muted)",
              }}
            >
              {music.repeatMode === "one" ? (
                <Repeat1 className="h-3.5 w-3.5" />
              ) : (
                <Repeat className="h-3.5 w-3.5" />
              )}
            </button>
          </div>
          <div
            className="flex w-full items-center gap-2 text-[10px]"
            style={{ color: "var(--av-text-subtle)" }}
          >
            <span className="w-8 text-right tabular-nums">
              {formatDuration(scrubMs ?? music.positionMs)}
            </span>
            <input
              type="range"
              aria-label="Позиция воспроизведения"
              min={0}
              max={Math.max(1, music.durationMs)}
              value={Math.min(
                scrubMs ?? music.positionMs,
                Math.max(1, music.durationMs)
              )}
              disabled={!music.selectedTrack}
              onChange={(e) => setScrubMs(Number(e.target.value))}
              onPointerUp={(e) => {
                const val = Number((e.target as HTMLInputElement).value);
                setScrubMs(null);
                music.seek(val);
              }}
              onKeyUp={(e) => {
                const val = Number((e.target as HTMLInputElement).value);
                setScrubMs(null);
                music.seek(val);
              }}
              className="h-1 flex-1 cursor-pointer appearance-none rounded-sm disabled:cursor-default"
              style={{
                accentColor: "var(--av-accent)",
                background: "var(--av-border-strong)",
              }}
            />
            <span className="w-8 tabular-nums">
              {formatDuration(music.durationMs)}
            </span>
          </div>
        </div>

        <div className="flex w-[240px] items-center justify-end gap-1">
          <button
            type="button"
            aria-label="Текст песни"
            onClick={() => music.setLyricsOpen(!music.lyricsOpen)}
            className="av-icon-btn h-7 w-7"
            style={{
              color: music.lyricsOpen
                ? "var(--av-accent)"
                : "var(--av-text-muted)",
            }}
            title="Текст песни"
          >
            <AlignLeft className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            aria-label="Эквалайзер и настройки"
            onClick={() => setSection("settings")}
            className="av-icon-btn h-7 w-7"
            title="Эквалайзер и настройки"
          >
            <SlidersHorizontal className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            aria-label="Очередь воспроизведения"
            onClick={() => music.setQueueOpen(!music.queueOpen)}
            className="av-icon-btn h-7 w-7"
            style={{
              color: music.queueOpen
                ? "var(--av-accent)"
                : "var(--av-text-muted)",
            }}
            title="Очередь воспроизведения"
          >
            <ListOrdered className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            aria-label="Мини-плеер"
            onClick={() => toggleMiniMode(true)}
            className="av-icon-btn h-7 w-7"
            title="Мини-плеер поверх окон"
          >
            <PictureInPicture2 className="h-3.5 w-3.5" />
          </button>
          <div className="flex items-center gap-1.5 pl-1.5">
            <Volume2
              className="h-3.5 w-3.5 shrink-0"
              style={{ color: "var(--av-text-muted)" }}
            />
            <input
              type="range"
              aria-label="Громкость"
              min={0}
              max={100}
              value={Math.round(music.volume * 100)}
              onChange={(e) => music.setVolume(Number(e.target.value) / 100)}
              className="h-1 w-16 cursor-pointer appearance-none rounded-sm"
              style={{
                accentColor: "var(--av-accent)",
                background: "var(--av-border-strong)",
              }}
            />
            <span
              className="w-7 text-right text-[10px] tabular-nums"
              style={{ color: "var(--av-text-subtle)" }}
            >
              {Math.round(music.volume * 100)}%
            </span>
          </div>
        </div>
      </footer>
      {/* Add to playlist modal overlay */}
      {playlistModalTrack && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4"
          onClick={() => setPlaylistModalTrack(null)}
        >
          <div
            className="av-surface w-full max-w-[380px] p-4 shadow-xl"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="mb-3 flex items-start justify-between gap-2">
              <div className="min-w-0">
                <div className="text-[13.5px] font-semibold">
                  Добавить в плейлист
                </div>
                <div
                  className="mt-0.5 truncate text-[11px]"
                  style={{ color: "var(--av-text-muted)" }}
                >
                  {playlistModalTrack.title} ·{" "}
                  {artistsLabel(playlistModalTrack)}
                </div>
              </div>
              <button
                type="button"
                aria-label="Закрыть"
                onClick={() => setPlaylistModalTrack(null)}
                className="av-icon-btn h-6 w-6 shrink-0"
              >
                <X className="h-3.5 w-3.5" />
              </button>
            </div>

            <div className="mb-3 max-h-[220px] space-y-1 overflow-y-auto">
              {music.playlists.length === 0 ? (
                <div
                  className="py-2 text-[12px]"
                  style={{ color: "var(--av-text-muted)" }}
                >
                  Плейлистов пока нет — создайте новый ниже.
                </div>
              ) : (
                music.playlists.map((pl) => (
                  <button
                    key={pl.id}
                    type="button"
                    onClick={async () => {
                      await music.addTrackToPlaylist(pl.id, playlistModalTrack);
                      setPlaylistModalTrack(null);
                    }}
                    className="flex w-full cursor-pointer items-center justify-between border px-3 py-2 text-left text-[12px] transition-colors hover:bg-[var(--av-hover)]"
                    style={{
                      borderColor: "var(--av-border)",
                      borderRadius: "var(--av-radius)",
                    }}
                  >
                    <span className="truncate font-medium">{pl.title}</span>
                    <span
                      className="ml-2 shrink-0 text-[10.5px] tabular-nums"
                      style={{ color: "var(--av-text-subtle)" }}
                    >
                      {pl.trackCount}
                    </span>
                  </button>
                ))
              )}
            </div>

            <form
              onSubmit={async (e) => {
                e.preventDefault();
                if (!newPlaylistName.trim()) return;
                const created = await music.createPlaylist(newPlaylistName);
                if (created) {
                  await music.addTrackToPlaylist(
                    created.id,
                    playlistModalTrack
                  );
                  setNewPlaylistName("");
                  setPlaylistModalTrack(null);
                }
              }}
              className="flex gap-2 border-t pt-3"
              style={{ borderColor: "var(--av-border)" }}
            >
              <input
                type="text"
                value={newPlaylistName}
                onChange={(e) => setNewPlaylistName(e.target.value)}
                placeholder="Новый плейлист..."
                aria-label="Название нового плейлиста"
                className="av-input flex-1"
              />
              <button
                type="submit"
                disabled={!newPlaylistName.trim()}
                className="av-btn-primary"
              >
                <Plus className="h-3.5 w-3.5" />
                <span>Создать</span>
              </button>
            </form>
          </div>
        </div>
      )}

      {/* Fullscreen Lyrics Overlay */}
      {lyricsFullscreen && (
        <div
          className="fixed inset-0 z-40 flex flex-col"
          style={{ background: "var(--av-bg)", color: "var(--av-text)" }}
        >
          <div
            className="flex items-center justify-between border-b px-6 py-3"
            style={{ borderColor: "var(--av-border)" }}
          >
            <span className="text-[12px] font-semibold uppercase tracking-wider" style={{ color: "var(--av-text-muted)" }}>
              Avero Music · Текст песни
            </span>
            <button
              type="button"
              onClick={() => setLyricsFullscreen(false)}
              className="av-btn"
            >
              <Minimize2 className="h-3.5 w-3.5" />
              <span>Свернуть (Esc)</span>
            </button>
          </div>
          <div className="grid min-h-0 flex-1 grid-cols-1 gap-8 overflow-hidden p-8 md:grid-cols-[300px_1fr]">
            <div className="flex flex-col items-center justify-center gap-4">
              <CoverThumb
                src={music.selectedTrack?.coverUrl}
                alt={music.selectedTrack?.title ?? ""}
                sizeClass="h-[240px] w-[240px]"
                iconSizeClass="h-12 w-12"
              />
              <div className="w-full max-w-[260px] text-center">
                <div className="truncate text-[16px] font-semibold">
                  {music.selectedTrack?.title ?? "Ничего не выбрано"}
                </div>
                <div
                  className="mt-0.5 truncate text-[13px]"
                  style={{ color: "var(--av-text-muted)" }}
                >
                  {music.selectedTrack ? artistsLabel(music.selectedTrack) : ""}
                </div>
              </div>
              <div className="flex w-full max-w-[260px] flex-col items-center gap-2">
                <div className="flex items-center gap-3">
                  <button
                    type="button"
                    onClick={music.playPrev}
                    className="av-icon-btn h-8 w-8"
                  >
                    <SkipBack className="h-4 w-4" />
                  </button>
                  <button
                    type="button"
                    onClick={music.togglePlayPause}
                    className="flex h-10 w-10 cursor-pointer items-center justify-center rounded-full text-white"
                    style={{ background: "var(--av-accent)" }}
                  >
                    {music.isPlaying ? (
                      <Pause className="h-4 w-4 fill-current" />
                    ) : (
                      <Play className="h-4 w-4 translate-x-[0.5px] fill-current" />
                    )}
                  </button>
                  <button
                    type="button"
                    onClick={() => music.playNext(false)}
                    className="av-icon-btn h-8 w-8"
                  >
                    <SkipForward className="h-4 w-4" />
                  </button>
                </div>
                <div
                  className="flex w-full items-center gap-2 text-[10.5px] tabular-nums"
                  style={{ color: "var(--av-text-subtle)" }}
                >
                  <span>{formatDuration(music.positionMs)}</span>
                  <input
                    type="range"
                    min={0}
                    max={Math.max(1, music.durationMs)}
                    value={Math.min(
                      music.positionMs,
                      Math.max(1, music.durationMs)
                    )}
                    onChange={(e) => music.seek(Number(e.target.value))}
                    className="h-1 flex-1 cursor-pointer appearance-none rounded-sm"
                    style={{
                      accentColor: "var(--av-accent)",
                      background: "var(--av-border-strong)",
                    }}
                  />
                  <span>{formatDuration(music.durationMs)}</span>
                </div>
              </div>
            </div>

            <div className="overflow-y-auto pr-4">
              {music.lyricsLoading ? (
                <div
                  className="pt-12 text-[16px]"
                  style={{ color: "var(--av-text-muted)" }}
                >
                  Загрузка текста...
                </div>
              ) : !music.selectedLyrics ? (
                <div
                  className="pt-12 text-[16px]"
                  style={{ color: "var(--av-text-muted)" }}
                >
                  Текст для этого трека недоступен.
                </div>
              ) : music.selectedLyrics.synced ? (
                <div className="space-y-3 py-12">
                  {music.selectedLyrics.lines.map((line, i) => {
                    const active = i === activeLyricIdx;
                    return (
                      <button
                        key={i}
                        ref={active ? activeFullLyricRef : null}
                        type="button"
                        onClick={() => music.seek(line.timeMs)}
                        className="block w-full cursor-pointer text-left text-[20px] leading-snug transition-colors hover:text-[var(--av-text)]"
                        style={{
                          color: active
                            ? "var(--av-text)"
                            : "var(--av-text-subtle)",
                          fontWeight: active ? 600 : 400,
                        }}
                      >
                        {line.text || "♪"}
                      </button>
                    );
                  })}
                </div>
              ) : (
                <pre className="whitespace-pre-wrap py-6 font-sans text-[17px] leading-relaxed">
                  {music.selectedLyrics.plain}
                </pre>
              )}
            </div>
          </div>
        </div>
      )}

      {/* Toast notice */}
      {music.actionNotice && (
        <div
          role="status"
          className="fixed right-4 bottom-[80px] z-40 border px-3 py-2 text-[12px] shadow-lg"
          style={{
            background: "var(--av-bg-elevated)",
            borderColor: "var(--av-border-strong)",
            borderRadius: "var(--av-radius)",
            color: "var(--av-text)",
          }}
        >
          {music.actionNotice}
        </div>
      )}
    </div>
  );
}

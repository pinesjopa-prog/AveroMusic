import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useSettingsStore } from "./useSettingsStore";
import type {
  AccountInfo,
  Album,
  AlbumDetails,
  Artist,
  ArtistDetails,
  DownloadedTrack,
  Label,
  LabelDetails,
  Lyrics,
  Playlist,
  SearchResult,
  StreamSource,
  Track,
  UpdateInfo,
  WaveSession,
  WaveSettings,
} from "../types/music";

export type RepeatMode = "off" | "all" | "one";
export type QueueSource = "list" | "wave";
export type SearchProvider = "yandex" | "youtube" | "soundcloud";

interface AudioProgressEvent {
  trackId: string;
  positionMs: number;
  durationMs: number;
  playing: boolean;
}

function syncLikedFlags(tracks: Track[], likedTracks: Track[]): Track[] {
  if (likedTracks.length === 0) return tracks;
  const likedSet = new Set(likedTracks.map((t) => t.id));
  return tracks.map((t) => (likedSet.has(t.id) ? { ...t, liked: true } : t));
}

let noticeTimer: number | undefined;

function syncIntegrations(
  track: Track | null,
  playing: boolean,
  positionMs: number,
  volume?: number
) {
  if (!track) {
    invoke("integrations_clear_track").catch(() => {});
    return;
  }
  const artist =
    track.artists.map((a) => a.name).join(", ") || "Неизвестный исполнитель";
  invoke("integrations_update_track", {
    trackId: track.id,
    title: track.title,
    artist,
    album: track.album?.title ?? null,
    coverUrl: track.coverUrl ?? null,
    liked: Boolean(track.liked),
    durationMs: track.durationMs,
    positionMs: Math.round(positionMs),
    volume: volume ?? useMusicStore.getState().volume,
    playing,
  }).catch(() => {});
}

interface MusicState {
  account: AccountInfo | null;
  authBusy: boolean;
  authError: string | null;
  loading: boolean;
  likedTracks: Track[];
  playlists: Playlist[];
  activePlaylist: Playlist | null;
  activePlaylistTracks: Track[];
  likedAlbums: Album[];
  activeAlbum: AlbumDetails | null;
  likedArtists: Artist[];
  activeArtist: ArtistDetails | null;
  activeLabel: LabelDetails | null;
  updateInfo: UpdateInfo | null;
  updateDismissed: boolean;
  waveSession: WaveSession | null;
  waveSettings: WaveSettings;
  waveStation: string;
  waveSeedLabel: string | null;
  waveLoadingMore: boolean;
  seenWaveIds: string[];
  searchQuery: string;
  searchProvider: SearchProvider;
  searchError: string | null;
  searchResult: SearchResult | null;

  downloads: DownloadedTrack[];
  downloadingIds: string[];
  actionNotice: string | null;

  // Player & Queue
  queue: Track[];
  queueIndex: number;
  queueSource: QueueSource;
  selectedTrack: Track | null;
  selectedStream: StreamSource | null;
  selectedLyrics: Lyrics | null;
  lyricsLoading: boolean;
  lyricsOpen: boolean;
  queueOpen: boolean;
  isPlaying: boolean;
  isBuffering: boolean;
  positionMs: number;
  durationMs: number;
  lastSeekAt: number;
  volume: number;
  shuffle: boolean;
  repeatMode: RepeatMode;
  playbackError: string | null;

  showNotice: (msg: string) => void;
  initAuth: () => Promise<() => void>;
  startOAuth: () => Promise<void>;
  loginWithToken: (token: string) => Promise<void>;
  logout: () => Promise<void>;

  loadLikedTracks: () => Promise<void>;
  loadPlaylists: () => Promise<void>;
  openPlaylist: (playlist: Playlist) => Promise<void>;
  closePlaylist: () => void;
  createPlaylist: (title: string) => Promise<Playlist | null>;
  renamePlaylist: (playlistId: string, title: string) => Promise<void>;
  deletePlaylist: (playlistId: string) => Promise<void>;
  setPlaylistVisibility: (playlistId: string, visibility: "public" | "private") => Promise<void>;
  movePlaylistTrack: (playlistId: string, fromIndex: number, toIndex: number) => Promise<void>;
  addTrackToPlaylist: (playlistId: string, track: Track) => Promise<void>;
  removeTrackFromPlaylist: (playlistId: string, trackId: string) => Promise<void>;

  loadLikedAlbums: () => Promise<void>;
  openAlbum: (albumId: string) => Promise<void>;
  closeAlbum: () => void;
  loadLikedArtists: () => Promise<void>;
  openArtist: (artistId: string) => Promise<void>;
  closeArtist: () => void;
  openLabel: (label: Label) => Promise<void>;
  closeLabel: () => void;
  checkForUpdates: (force?: boolean) => Promise<UpdateInfo | null>;
  dismissUpdate: () => void;
  loadWave: (settings?: WaveSettings, applySettings?: boolean) => Promise<void>;
  loadMoreWave: () => Promise<void>;
  startWaveByTrack: (track: Track) => Promise<void>;
  resetToPersonalWave: () => Promise<void>;
  setSearchQuery: (q: string) => void;
  setSearchProvider: (p: SearchProvider) => void;
  runSearch: (q: string, provider?: SearchProvider) => Promise<void>;

  loadDownloads: () => Promise<void>;
  downloadTrack: (track: Track) => Promise<void>;
  removeDownload: (trackId: string) => Promise<void>;

  playTrack: (track: Track, contextQueue?: Track[], source?: QueueSource) => Promise<void>;
  selectTrack: (track: Track) => Promise<void>;
  togglePlayPause: () => Promise<void>;
  playNext: (auto?: boolean) => Promise<void>;
  playPrev: () => Promise<void>;
  seek: (ms: number) => Promise<void>;
  setVolume: (v: number) => Promise<void>;
  toggleShuffle: () => void;
  cycleRepeatMode: () => void;
  toggleLike: (track: Track) => Promise<void>;
  setLyricsOpen: (open: boolean) => void;
  loadLyricsForCurrent: () => Promise<void>;
  setQueueOpen: (open: boolean) => void;
}

export const useMusicStore = create<MusicState>((set, get) => ({
  account: null,
  authBusy: false,
  authError: null,
  loading: false,
  likedTracks: [],
  playlists: [],
  activePlaylist: null,
  activePlaylistTracks: [],
  likedAlbums: [],
  activeAlbum: null,
  likedArtists: [],
  activeArtist: null,
  activeLabel: null,
  updateInfo: null,
  updateDismissed: false,
  waveSession: null,
  waveSettings: { mood: "all", character: "default", language: "any" },
  waveStation: "user:onyourwave",
  waveSeedLabel: null,
  waveLoadingMore: false,
  seenWaveIds: [],
  searchQuery: "",
  searchProvider: "yandex",
  searchError: null,
  searchResult: null,

  downloads: [],
  downloadingIds: [],
  actionNotice: null,

  queue: [],
  queueIndex: -1,
  queueSource: "list",
  selectedTrack: null,
  selectedStream: null,
  selectedLyrics: null,
  lyricsLoading: false,
  lyricsOpen: false,
  queueOpen: false,
  isPlaying: false,
  isBuffering: false,
  positionMs: 0,
  durationMs: 0,
  lastSeekAt: 0,
  volume: 0.72,
  shuffle: false,
  repeatMode: "off",
  playbackError: null,

  showNotice: (msg) => {
    set({ actionNotice: msg });
    if (noticeTimer) window.clearTimeout(noticeTimer);
    noticeTimer = window.setTimeout(() => {
      set({ actionNotice: null });
    }, 2600);
  },

  initAuth: async () => {
    get().loadDownloads();
    try {
      const extLiked = await invoke<Track[]>("external_get_liked_tracks");
      if (extLiked.length > 0) {
        set((s) => {
          const map = new Map<string, Track>();
          for (const t of extLiked) map.set(t.id, { ...t, liked: true });
          for (const t of s.likedTracks) map.set(t.id, t);
          return { likedTracks: Array.from(map.values()) };
        });
      }
    } catch {
      // Ignore outside Tauri
    }
    try {
      const account = await invoke<AccountInfo | null>("yandex_get_account");
      set({ account });
      if (account) {
        get().loadLikedTracks();
        get().loadPlaylists();
      }
    } catch {
      // Ignore outside Tauri
    }

    const unlisteners: Array<() => void> = [];
    try {
      unlisteners.push(
        await listen<AccountInfo | null>("auth-updated", (event) => {
          set({ account: event.payload, authError: null, authBusy: false });
          if (event.payload) {
            get().loadLikedTracks();
            get().loadPlaylists();
          }
        })
      );
      unlisteners.push(
        await listen<string>("auth-error", (event) => {
          set({ authError: event.payload, authBusy: false });
        })
      );
      unlisteners.push(
        await listen("auth-cancelled", () => {
          set({ authBusy: false });
        })
      );
      unlisteners.push(
        await listen<AudioProgressEvent>("audio-progress", (event) => {
          const p = event.payload;
          if (Date.now() - get().lastSeekAt < 350) {
            return;
          }
          set({
            positionMs: p.positionMs,
            durationMs: p.durationMs > 0 ? p.durationMs : get().durationMs,
            isPlaying: p.playing,
          });
        })
      );
      unlisteners.push(
        await listen<string>("audio-ended", () => {
          get().playNext(true);
        })
      );
      unlisteners.push(
        await listen<string>("audio-error", (event) => {
          set({
            playbackError: event.payload,
            isBuffering: false,
            isPlaying: false,
          });
        })
      );
      unlisteners.push(
        await listen<string>("media-control", (event) => {
          const act = event.payload;
          if (act === "play-pause" || act === "toggle") {
            get().togglePlayPause();
          } else if (act === "play" && !get().isPlaying) {
            get().togglePlayPause();
          } else if (act === "pause" && get().isPlaying) {
            get().togglePlayPause();
          } else if (act === "next") {
            get().playNext(false);
          } else if (act === "prev") {
            get().playPrev();
          } else if (act === "like") {
            const cur = get().selectedTrack;
            if (cur) get().toggleLike(cur);
          } else if (act === "stop") {
            invoke("audio_stop").catch(() => {});
            set({ isPlaying: false });
            syncIntegrations(null, false, 0);
          }
        })
      );
      unlisteners.push(
        await listen<number>("media-seek", (event) => {
          if (typeof event.payload === "number") {
            get().seek(event.payload);
          }
        })
      );
    } catch {
      // Ignore outside Tauri
    }

    return () => {
      for (const fn of unlisteners) fn();
    };
  },

  startOAuth: async () => {
    set({ authBusy: true, authError: null });
    try {
      await invoke("yandex_start_oauth");
    } catch (e) {
      set({ authError: String(e), authBusy: false });
    }
  },

  loginWithToken: async (token) => {
    set({ authBusy: true, authError: null });
    try {
      const account = await invoke<AccountInfo>("yandex_login_with_token", { token });
      set({ account, authBusy: false });
      await Promise.all([get().loadLikedTracks(), get().loadPlaylists()]);
    } catch (e) {
      set({ authError: String(e), authBusy: false });
    }
  },

  logout: async () => {
    try {
      await invoke("audio_stop");
      await invoke("yandex_logout");
      syncIntegrations(null, false, 0);
      useSettingsStore.getState().setDynamicAccent(null);
    } finally {
      set({
        account: null,
        likedTracks: [],
        playlists: [],
        activePlaylist: null,
        activePlaylistTracks: [],
        likedAlbums: [],
        activeAlbum: null,
        likedArtists: [],
        waveSession: null,
        seenWaveIds: [],
        searchResult: null,
        queue: [],
        queueIndex: -1,
        selectedTrack: null,
        selectedStream: null,
        selectedLyrics: null,
        isPlaying: false,
        isBuffering: false,
        positionMs: 0,
        durationMs: 0,
        playbackError: null,
      });
    }
  },

  loadLikedTracks: async () => {
    set({ loading: true });
    try {
      const [yaTracks, extTracks] = await Promise.all([
        get().account
          ? invoke<Track[]>("yandex_get_liked_tracks")
          : Promise.resolve([]),
        invoke<Track[]>("external_get_liked_tracks").catch(() => [] as Track[]),
      ]);
      const seen = new Set<string>();
      const merged: Track[] = [];
      for (const t of [...extTracks, ...yaTracks]) {
        if (!seen.has(t.id)) {
          seen.add(t.id);
          merged.push({ ...t, liked: true });
        }
      }
      set({ likedTracks: merged, loading: false });
    } catch {
      set({ loading: false });
    }
  },

  loadPlaylists: async () => {
    if (!get().account) return;
    try {
      const playlists = await invoke<Playlist[]>("yandex_get_playlists");
      set({ playlists });
    } catch {
      // ignore
    }
  },

  openPlaylist: async (playlist) => {
    set({ activePlaylist: playlist, activePlaylistTracks: [], loading: true });
    try {
      const tracks = await invoke<Track[]>("yandex_get_playlist_tracks", {
        playlistId: playlist.id,
      });
      set({
        activePlaylistTracks: syncLikedFlags(tracks, get().likedTracks),
        loading: false,
      });
    } catch {
      set({ loading: false });
    }
  },

  closePlaylist: () => set({ activePlaylist: null, activePlaylistTracks: [] }),

  createPlaylist: async (title) => {
    if (!get().account || !title.trim()) return null;
    try {
      const pl = await invoke<Playlist>("yandex_playlist_create", {
        title: title.trim(),
      });
      set((s) => ({ playlists: [pl, ...s.playlists] }));
      get().showNotice(`Создан плейлист «${pl.title}»`);
      return pl;
    } catch (e) {
      get().showNotice(`Ошибка: ${String(e)}`);
      return null;
    }
  },

  renamePlaylist: async (playlistId, title) => {
    const trimmed = title.trim();
    if (!trimmed) return;
    try {
      const updated = await invoke<Playlist>("yandex_playlist_rename", {
        playlistId,
        title: trimmed,
      });
      set((s) => ({
        playlists: s.playlists.map((p) =>
          p.id === playlistId ? { ...p, title: updated.title } : p
        ),
        activePlaylist:
          s.activePlaylist?.id === playlistId
            ? { ...s.activePlaylist, title: updated.title }
            : s.activePlaylist,
      }));
      get().showNotice("Плейлист переименован");
    } catch (e) {
      get().showNotice(`Ошибка: ${String(e)}`);
    }
  },

  deletePlaylist: async (playlistId) => {
    try {
      await invoke("yandex_playlist_delete", { playlistId });
      set((s) => ({
        playlists: s.playlists.filter((p) => p.id !== playlistId),
        activePlaylist:
          s.activePlaylist?.id === playlistId ? null : s.activePlaylist,
        activePlaylistTracks:
          s.activePlaylist?.id === playlistId ? [] : s.activePlaylistTracks,
      }));
      get().showNotice("Плейлист удалён");
    } catch (e) {
      get().showNotice(`Ошибка: ${String(e)}`);
    }
  },

  setPlaylistVisibility: async (playlistId, visibility) => {
    try {
      const updated = await invoke<Playlist>("yandex_playlist_set_visibility", {
        playlistId,
        visibility,
      });
      set((s) => ({
        playlists: s.playlists.map((p) =>
          p.id === playlistId
            ? { ...p, visibility: updated.visibility ?? visibility }
            : p
        ),
        activePlaylist:
          s.activePlaylist?.id === playlistId
            ? {
                ...s.activePlaylist,
                visibility: updated.visibility ?? visibility,
              }
            : s.activePlaylist,
      }));
      get().showNotice(
        visibility === "public"
          ? "Плейлист стал публичным"
          : "Плейлист стал приватным"
      );
    } catch (e) {
      get().showNotice(`Ошибка: ${String(e)}`);
    }
  },

  movePlaylistTrack: async (playlistId, fromIndex, toIndex) => {
    const prev = get().activePlaylistTracks;
    if (
      fromIndex === toIndex ||
      fromIndex < 0 ||
      toIndex < 0 ||
      fromIndex >= prev.length ||
      toIndex >= prev.length
    ) {
      return;
    }
    const next = [...prev];
    const [moved] = next.splice(fromIndex, 1);
    next.splice(toIndex, 0, moved);
    set({ activePlaylistTracks: next });
    try {
      await invoke("yandex_playlist_move_track", {
        playlistId,
        fromIndex,
        toIndex,
      });
    } catch (e) {
      set({ activePlaylistTracks: prev });
      get().showNotice(`Ошибка перемещения: ${String(e)}`);
    }
  },

  addTrackToPlaylist: async (playlistId, track) => {
    try {
      await invoke("yandex_playlist_add_track", {
        playlistId,
        trackId: track.id,
        albumId: track.album?.id ?? null,
      });
      set((s) => ({
        playlists: s.playlists.map((p) =>
          p.id === playlistId ? { ...p, trackCount: p.trackCount + 1 } : p
        ),
        activePlaylistTracks:
          s.activePlaylist?.id === playlistId
            ? [track, ...s.activePlaylistTracks]
            : s.activePlaylistTracks,
      }));
      const targetName =
        get().playlists.find((p) => p.id === playlistId)?.title ?? "плейлист";
      get().showNotice(`Добавлено в «${targetName}»`);
    } catch (e) {
      get().showNotice(`Ошибка: ${String(e)}`);
    }
  },

  removeTrackFromPlaylist: async (playlistId, trackId) => {
    try {
      await invoke("yandex_playlist_remove_track", { playlistId, trackId });
      set((s) => ({
        playlists: s.playlists.map((p) =>
          p.id === playlistId
            ? { ...p, trackCount: Math.max(0, p.trackCount - 1) }
            : p
        ),
        activePlaylistTracks: s.activePlaylistTracks.filter(
          (t) => t.id !== trackId
        ),
      }));
      get().showNotice("Трек удалён из плейлиста");
    } catch (e) {
      get().showNotice(`Ошибка: ${String(e)}`);
    }
  },

  loadLikedAlbums: async () => {
    if (!get().account) return;
    set({ loading: true });
    try {
      const albums = await invoke<Album[]>("yandex_get_liked_albums");
      set({ likedAlbums: albums, loading: false });
    } catch {
      set({ loading: false });
    }
  },

  openAlbum: async (albumId) => {
    set({ loading: true });
    try {
      const details = await invoke<AlbumDetails>("yandex_get_album_tracks", {
        albumId,
      });
      details.tracks = syncLikedFlags(details.tracks, get().likedTracks);
      set({ activeAlbum: details, loading: false });
    } catch {
      set({ loading: false });
    }
  },

  closeAlbum: () => set({ activeAlbum: null }),

  loadLikedArtists: async () => {
    if (!get().account) return;
    set({ loading: true });
    try {
      const artists = await invoke<Artist[]>("yandex_get_liked_artists");
      set({ likedArtists: artists, loading: false });
    } catch {
      set({ loading: false });
    }
  },

  openArtist: async (artistId) => {
    set({ loading: true });
    try {
      const details = await invoke<ArtistDetails>(
        "yandex_get_artist_details",
        { artistId }
      );
      details.tracks = syncLikedFlags(details.tracks, get().likedTracks);
      set({ activeArtist: details, loading: false });
    } catch (e) {
      set({ loading: false });
      get().showNotice(`Не удалось открыть артиста: ${String(e)}`);
    }
  },

  closeArtist: () => set({ activeArtist: null }),

  openLabel: async (label) => {
    set({ loading: true });
    try {
      const details = await invoke<LabelDetails>("yandex_get_label_details", {
        labelId: label.id,
        labelName: label.name,
      });
      set({ activeLabel: details, loading: false });
    } catch (e) {
      set({ loading: false });
      get().showNotice(`Не удалось открыть лейбл: ${String(e)}`);
    }
  },

  closeLabel: () => set({ activeLabel: null }),

  checkForUpdates: async (force = false) => {
    try {
      const info = await invoke<UpdateInfo>("check_for_updates");
      set((s) => ({
        updateInfo: info,
        updateDismissed: force ? false : s.updateDismissed,
      }));
      return info;
    } catch {
      return null;
    }
  },

  dismissUpdate: () => set({ updateDismissed: true }),

  loadWave: async (nextSettings, applySettings = false) => {
    if (!get().account) return;
    const settings = nextSettings ?? get().waveSettings;
    const station = get().waveStation || "user:onyourwave";
    set({ waveSettings: settings, loading: true, seenWaveIds: [] });

    try {
      const first: WaveSession = await invoke<WaveSession>(
        "yandex_wave_tracks",
        {
          settings,
          lastTrackId: null,
          applySettings: applySettings && station === "user:onyourwave",
          station,
        }
      );
      const seen = new Set<string>(first.tracks.map((t) => t.id));
      const synced = syncLikedFlags(first.tracks, get().likedTracks);
      set({
        waveSession: { batchId: first.batchId, tracks: synced, settings },
        seenWaveIds: Array.from(seen),
        loading: false,
      });

      get()
        .loadMoreWave()
        .then(() => get().loadMoreWave())
        .catch(() => {});
    } catch {
      set({ loading: false });
    }
  },

  startWaveByTrack: async (track) => {
    if (!get().account) return;
    const station = `track:${track.id}`;
    const artist =
      track.artists.map((a) => a.name).join(", ") || "Неизвестный исполнитель";
    set({
      waveStation: station,
      waveSeedLabel: `${track.title} — ${artist}`,
      waveSession: null,
      seenWaveIds: [track.id],
      loading: true,
    });

    try {
      const first: WaveSession = await invoke<WaveSession>(
        "yandex_wave_tracks",
        {
          settings: get().waveSettings,
          lastTrackId: null,
          applySettings: false,
          station,
        }
      );
      const seen = new Set<string>([track.id, ...first.tracks.map((t) => t.id)]);
      const synced = syncLikedFlags(first.tracks, get().likedTracks);
      set({
        waveSession: {
          batchId: first.batchId,
          tracks: synced,
          settings: get().waveSettings,
        },
        seenWaveIds: Array.from(seen),
        loading: false,
      });

      if (synced.length > 0) {
        get().playTrack(synced[0], synced, "wave");
      }
      get()
        .loadMoreWave()
        .then(() => get().loadMoreWave())
        .catch(() => {});
    } catch (e) {
      set({ loading: false });
      get().showNotice(`Не удалось запустить волну по треку: ${String(e)}`);
    }
  },

  resetToPersonalWave: async () => {
    set({ waveStation: "user:onyourwave", waveSeedLabel: null });
    await get().loadWave(get().waveSettings, false);
  },

  loadMoreWave: async () => {
    const {
      account,
      waveLoadingMore,
      waveSession,
      waveSettings,
      waveStation,
      seenWaveIds,
    } = get();
    if (!account || waveLoadingMore) return;
    set({ waveLoadingMore: true });

    const currentTracks = waveSession?.tracks ?? [];
    const lastTrackId =
      currentTracks.length > 0
        ? currentTracks[currentTracks.length - 1].id
        : null;
    const seen = new Set(seenWaveIds);

    try {
      const more = await invoke<WaveSession>("yandex_wave_tracks", {
        settings: waveSettings,
        lastTrackId,
        applySettings: false,
        station: waveStation || "user:onyourwave",
      });
      const fresh: Track[] = [];
      for (const t of more.tracks) {
        if (!seen.has(t.id)) {
          seen.add(t.id);
          fresh.push(t);
        }
      }
      const syncedFresh = syncLikedFlags(fresh, get().likedTracks);
      set((s) => ({
        waveSession: {
          batchId: more.batchId || s.waveSession?.batchId || "",
          tracks: [...(s.waveSession?.tracks ?? []), ...syncedFresh],
          settings: waveSettings,
        },
        queue:
          s.queueSource === "wave" && syncedFresh.length > 0
            ? [...s.queue, ...syncedFresh]
            : s.queue,
        seenWaveIds: Array.from(seen),
        waveLoadingMore: false,
      }));
    } catch {
      set({ waveLoadingMore: false });
    }
  },

  setSearchQuery: (q) => set({ searchQuery: q }),

  setSearchProvider: (p) => {
    set({ searchProvider: p, searchError: null, searchResult: null });
    const q = get().searchQuery;
    if (q.trim()) {
      get().runSearch(q, p);
    }
  },

  runSearch: async (q, providerOverride) => {
    const provider = providerOverride ?? get().searchProvider;
    const trimmed = q.trim();
    if (!trimmed) {
      set({ searchResult: null, searchError: null });
      return;
    }
    if (provider === "yandex" && !get().account) {
      set({ searchResult: null, searchError: null });
      return;
    }
    set({ loading: true, searchError: null });
    try {
      const result =
        provider === "yandex"
          ? await invoke<SearchResult>("yandex_search", { query: trimmed })
          : await invoke<SearchResult>("provider_search", {
              providerId: provider,
              query: trimmed,
            });
      result.tracks = syncLikedFlags(result.tracks, get().likedTracks);
      set({ searchResult: result, loading: false, searchError: null });
    } catch (e) {
      set({ searchResult: null, loading: false, searchError: String(e) });
    }
  },

  loadDownloads: async () => {
    try {
      const items = await invoke<DownloadedTrack[]>("downloads_list");
      set({ downloads: items });
    } catch {
      // Ignore outside Tauri
    }
  },

  downloadTrack: async (track) => {
    if (get().downloadingIds.includes(track.id)) return;
    set((s) => ({ downloadingIds: [...s.downloadingIds, track.id] }));
    try {
      const saved = await invoke<DownloadedTrack>("downloads_save_track", {
        track,
      });
      set((s) => ({
        downloads: [
          saved,
          ...s.downloads.filter((d) => d.track.id !== track.id),
        ],
        downloadingIds: s.downloadingIds.filter((id) => id !== track.id),
      }));
      get().showNotice(`Скачано: ${track.title}`);
    } catch (e) {
      set((s) => ({
        downloadingIds: s.downloadingIds.filter((id) => id !== track.id),
      }));
      get().showNotice(`Ошибка загрузки: ${String(e)}`);
    }
  },

  removeDownload: async (trackId) => {
    try {
      await invoke("downloads_remove_track", { trackId });
      set((s) => ({
        downloads: s.downloads.filter((d) => d.track.id !== trackId),
      }));
      get().showNotice("Удалено из загрузок");
    } catch (e) {
      get().showNotice(`Ошибка: ${String(e)}`);
    }
  },

  playTrack: async (track, contextQueue, source) => {
    const queue =
      contextQueue && contextQueue.length > 0 ? contextQueue : get().queue;
    const queueSource = source ?? get().queueSource;
    const idx = queue.findIndex((t) => t.id === track.id);
    const nextQueue = idx >= 0 ? queue : [track];
    const nextIndex = idx >= 0 ? idx : 0;

    set({
      queue: nextQueue,
      queueIndex: nextIndex,
      queueSource,
      selectedTrack: track,
      selectedStream: null,
      selectedLyrics: null,
      isBuffering: true,
      isPlaying: false,
      positionMs: 0,
      durationMs: track.durationMs,
      playbackError: null,
    });

    // Load lyrics in parallel instead of waiting for audio file download
    if (get().lyricsOpen) {
      get().loadLyricsForCurrent().catch(() => {});
    }

    // Dynamic accent color from album cover
    if (
      track.coverUrl &&
      useSettingsStore.getState().settings.appearance.accentFromCover
    ) {
      invoke<string | null>("extract_cover_accent", { url: track.coverUrl })
        .then((color) => {
          if (get().selectedTrack?.id === track.id) {
            useSettingsStore.getState().setDynamicAccent(color);
          }
        })
        .catch(() => {});
    } else if (!track.coverUrl) {
      useSettingsStore.getState().setDynamicAccent(null);
    }

    try {
      const stream = await invoke<StreamSource>("audio_play_track", {
        trackId: track.id,
        durationMs: track.durationMs,
      });
      set({ selectedStream: stream, isBuffering: false, isPlaying: true });
      await invoke("audio_set_volume", { volume: get().volume });
      syncIntegrations(track, true, 0);
    } catch (e) {
      set({
        playbackError: String(e),
        isBuffering: false,
        isPlaying: false,
      });
    }

    if (queueSource === "wave") {
      if (get().waveSession?.batchId) {
        invoke("yandex_wave_feedback", {
          batchId: get().waveSession!.batchId,
          feedbackType: "trackStarted",
          trackId: track.id,
          totalPlayedSeconds: null,
          station: get().waveStation,
        }).catch(() => {});
      }
      if (nextQueue.length - nextIndex <= 3) {
        get().loadMoreWave();
      }
    }
  },

  selectTrack: async (track) => {
    await get().playTrack(track);
  },

  togglePlayPause: async () => {
    const { isPlaying, selectedTrack, queue, queueIndex } = get();
    if (!selectedTrack) {
      if (queue.length > 0) {
        const first = queue[Math.max(0, queueIndex)];
        if (first) await get().playTrack(first);
      }
      return;
    }
    if (isPlaying) {
      await invoke("audio_pause");
      set({ isPlaying: false });
      syncIntegrations(selectedTrack, false, get().positionMs);
    } else {
      await invoke("audio_resume");
      set({ isPlaying: true });
      syncIntegrations(selectedTrack, true, get().positionMs);
    }
  },

  playNext: async (auto = false) => {
    const {
      queue,
      queueIndex,
      repeatMode,
      shuffle,
      queueSource,
      selectedTrack,
      positionMs,
      waveSession,
    } = get();

    if (queueSource === "wave" && selectedTrack && waveSession?.batchId) {
      invoke("yandex_wave_feedback", {
        batchId: waveSession.batchId,
        feedbackType: auto ? "trackFinished" : "skip",
        trackId: selectedTrack.id,
        totalPlayedSeconds: positionMs / 1000,
        station: get().waveStation,
      }).catch(() => {});
    }

    if (queue.length === 0) return;

    if (auto && repeatMode === "one" && selectedTrack) {
      await get().playTrack(selectedTrack, queue, queueSource);
      return;
    }

    let nextIdx = queueIndex + 1;
    if (shuffle && queue.length > 1) {
      nextIdx = Math.floor(Math.random() * queue.length);
      if (nextIdx === queueIndex) nextIdx = (nextIdx + 1) % queue.length;
    } else if (nextIdx >= queue.length) {
      if (repeatMode === "all") {
        nextIdx = 0;
      } else {
        set({ isPlaying: false });
        return;
      }
    }

    const nextTrack = queue[nextIdx];
    if (nextTrack) {
      await get().playTrack(nextTrack, queue, queueSource);
    }
  },

  playPrev: async () => {
    const { queue, queueIndex, positionMs, queueSource } = get();
    if (positionMs > 3000) {
      await get().seek(0);
      return;
    }
    if (queue.length === 0) return;
    const prevIdx = queueIndex > 0 ? queueIndex - 1 : queue.length - 1;
    const prevTrack = queue[prevIdx];
    if (prevTrack) {
      await get().playTrack(prevTrack, queue, queueSource);
    }
  },

  seek: async (ms) => {
    const clamped = Math.max(
      0,
      get().durationMs > 0 ? Math.min(ms, get().durationMs) : ms
    );
    set({ positionMs: clamped, lastSeekAt: Date.now() });
    try {
      await invoke("audio_seek", { positionMs: Math.round(clamped) });
      syncIntegrations(get().selectedTrack, get().isPlaying, clamped);
    } catch {
      // ignore
    }
  },

  setVolume: async (v) => {
    const clamped = Math.max(0, Math.min(1, v));
    set({ volume: clamped });
    try {
      await invoke("audio_set_volume", { volume: clamped });
    } catch {
      // ignore
    }
    const { selectedTrack, isPlaying, positionMs } = get();
    if (selectedTrack) {
      syncIntegrations(selectedTrack, isPlaying, positionMs, clamped);
    }
  },

  toggleShuffle: () => set((s) => ({ shuffle: !s.shuffle })),

  cycleRepeatMode: () =>
    set((s) => ({
      repeatMode:
        s.repeatMode === "off" ? "all" : s.repeatMode === "all" ? "one" : "off",
    })),

  toggleLike: async (track) => {
    const nextLiked = !track.liked;
    try {
      if (track.providerId === "yandex") {
        await invoke("yandex_toggle_like", { trackId: track.id, liked: nextLiked });
      } else {
        await invoke("external_toggle_like", { track, liked: nextLiked });
      }
      const patch = (t: Track) =>
        t.id === track.id ? { ...t, liked: nextLiked } : t;
      set((s) => {
        const nextLikedList = nextLiked
          ? [
              { ...track, liked: true },
              ...s.likedTracks.filter((t) => t.id !== track.id),
            ]
          : s.likedTracks.filter((t) => t.id !== track.id);

        return {
          likedTracks: nextLikedList,
          activePlaylistTracks: s.activePlaylistTracks.map(patch),
          activeAlbum: s.activeAlbum
            ? { ...s.activeAlbum, tracks: s.activeAlbum.tracks.map(patch) }
            : null,
          searchResult: s.searchResult
            ? { ...s.searchResult, tracks: s.searchResult.tracks.map(patch) }
            : null,
          queue: s.queue.map(patch),
          downloads: s.downloads.map((d) => ({ ...d, track: patch(d.track) })),
          waveSession: s.waveSession
            ? { ...s.waveSession, tracks: s.waveSession.tracks.map(patch) }
            : null,
          selectedTrack:
            s.selectedTrack?.id === track.id
              ? { ...s.selectedTrack, liked: nextLiked }
              : s.selectedTrack,
        };
      });
      get().showNotice(
        nextLiked ? "Добавлено в любимые треки" : "Удалено из любимых"
      );
      const { selectedTrack, isPlaying, positionMs, volume } = get();
      if (selectedTrack?.id === track.id) {
        syncIntegrations(selectedTrack, isPlaying, positionMs, volume);
      }
    } catch (e) {
      get().showNotice(`Ошибка лайка: ${String(e)}`);
    }
  },

  loadLyricsForCurrent: async () => {
    const track = get().selectedTrack;
    if (!track) return;
    set({ lyricsLoading: true });
    try {
      const lyrics = await invoke<Lyrics | null>("yandex_get_lyrics", {
        trackId: track.id,
      });
      set({ selectedLyrics: lyrics, lyricsLoading: false });
    } catch {
      set({ selectedLyrics: null, lyricsLoading: false });
    }
  },

  setLyricsOpen: async (open) => {
    set({ lyricsOpen: open, queueOpen: open ? false : get().queueOpen });
    const track = get().selectedTrack;
    if (open && track && !get().selectedLyrics) {
      await get().loadLyricsForCurrent();
    }
  },

  setQueueOpen: (open) =>
    set({ queueOpen: open, lyricsOpen: open ? false : get().lyricsOpen }),
}));

export type ContentKind = "music" | "podcast" | "audiobook" | "unknown";
export type AudioQuality = "standard" | "high" | "lossless";

export interface AccountInfo {
  providerId: string;
  uid: string;
  login: string;
  displayName: string;
  hasPlus: boolean;
}

export interface Artist {
  id: string;
  providerId: string;
  name: string;
  coverUrl: string | null;
}

export interface Label {
  id: string;
  name: string;
}

export interface Album {
  id: string;
  providerId: string;
  title: string;
  year: number | null;
  coverUrl: string | null;
  artists: Artist[];
  contentKind: ContentKind;
  labels?: Label[];
}

export interface Track {
  id: string;
  providerId: string;
  title: string;
  artists: Artist[];
  album: Album | null;
  durationMs: number;
  coverUrl: string | null;
  contentKind: ContentKind;
  liked: boolean;
  availableQualities: AudioQuality[];
}

export interface AlbumDetails {
  album: Album;
  tracks: Track[];
}

export interface ArtistDetails {
  artist: Artist;
  tracks: Track[];
  albums: Album[];
}

export interface LabelDetails {
  label: Label;
  albums: Album[];
  artists: Artist[];
}

export interface UpdateInfo {
  currentVersion: string;
  latestVersion: string;
  hasUpdate: boolean;
  releaseUrl: string;
  downloadUrl?: string | null;
  notes?: string | null;
}

export interface Playlist {
  id: string;
  providerId: string;
  title: string;
  description: string | null;
  coverUrl: string | null;
  trackCount: number;
  visibility?: string | null;
}

export interface LyricsLine {
  timeMs: number;
  text: string;
}

export interface Lyrics {
  synced: boolean;
  lines: LyricsLine[];
  plain: string | null;
}

export interface StreamSource {
  url: string;
  quality: AudioQuality;
  codec: string;
  bitrateKbps: number | null;
}

export interface SearchResult {
  tracks: Track[];
  albums: Album[];
  artists: Artist[];
  playlists: Playlist[];
}

export interface WaveSettings {
  mood?: string | null;
  character?: string | null;
  language?: string | null;
}

export interface WaveSession {
  batchId: string;
  tracks: Track[];
  settings: WaveSettings;
}

export interface DownloadedTrack {
  track: Track;
  filePath: string;
  codec: string;
  sizeBytes: number;
  downloadedAt: number;
}

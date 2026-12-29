export interface ProviderCapabilities {
  wave: boolean;
  lossless: boolean;
  lyrics: boolean;
  downloads: boolean;
  likes: boolean;
}

export interface ProviderInfo {
  id: string;
  name: string;
  enabled: boolean;
  authenticated: boolean;
  capabilities: ProviderCapabilities;
}

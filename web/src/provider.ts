export type ProviderId = 'api' | 'local';

export type ProviderInfo = {
  available: boolean;
  model: string | null;
};

export type ProviderStatus = {
  providers: Record<ProviderId, ProviderInfo>;
  defaultProvider: ProviderId | null;
  pipeline?: { enabled: boolean; ready: boolean; message: string | null };
};

export function chooseProvider(status: ProviderStatus, saved: string | null): ProviderId | null {
  if ((saved === 'api' || saved === 'local') && status.providers[saved].available) return saved;
  if (status.defaultProvider && status.providers[status.defaultProvider].available) return status.defaultProvider;
  if (status.providers.api.available) return 'api';
  if (status.providers.local.available) return 'local';
  return null;
}

export function analysisPayload(problem: string, provider: ProviderId, use3d=false): { problem: string; provider: ProviderId; use3d?:boolean } {
  return use3d?{ problem, provider, use3d:true }:{problem,provider};
}

type PreferenceStorage = Pick<Storage, 'getItem' | 'setItem'>;

export function readProviderPreference(storage: PreferenceStorage): string | null {
  try { return storage.getItem('physics-provider'); }
  catch { return null; }
}

export function saveProviderPreference(storage: PreferenceStorage, provider: ProviderId): void {
  try { storage.setItem('physics-provider', provider); }
  catch { /* The in-memory selection remains authoritative. */ }
}

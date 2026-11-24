export type ProviderId = 'api' | 'local';

export type ProviderInfo = {
  available: boolean;
  model: string | null;
};

export type ProviderStatus = {
  providers: Record<ProviderId, ProviderInfo>;
  defaultProvider: ProviderId | null;
};

export function chooseProvider(status: ProviderStatus, saved: string | null): ProviderId | null {
  if ((saved === 'api' || saved === 'local') && status.providers[saved].available) return saved;
  if (status.defaultProvider && status.providers[status.defaultProvider].available) return status.defaultProvider;
  if (status.providers.api.available) return 'api';
  if (status.providers.local.available) return 'local';
  return null;
}

export function analysisPayload(problem: string, provider: ProviderId): { problem: string; provider: ProviderId } {
  return { problem, provider };
}

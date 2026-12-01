import { describe, expect, test } from 'vitest';
import { analysisPayload, chooseProvider, readProviderPreference, saveProviderPreference, type ProviderStatus } from './provider';
test('3D is explicit; 2D payload stays backward compatible',()=>{
  expect(analysisPayload('problem','api')).toEqual({problem:'problem',provider:'api'});
  expect(analysisPayload('problem','api',true)).toEqual({problem:'problem',provider:'api',use3d:true});
});

const status = (api: boolean, local: boolean, defaultProvider: 'api' | 'local' | null): ProviderStatus => ({
  providers: {
    api: { available: api, model: 'cloud-model' },
    local: { available: local, model: local ? 'local-model' : null },
  },
  defaultProvider,
});

describe('chooseProvider', () => {
  test('prefers the API default when both providers are available', () => {
    expect(chooseProvider(status(true, true, 'api'), null)).toBe('api');
  });

  test('keeps a saved provider when it is still available', () => {
    expect(chooseProvider(status(true, true, 'api'), 'local')).toBe('local');
  });

  test('replaces a stale saved provider with the available default', () => {
    expect(chooseProvider(status(true, false, 'api'), 'local')).toBe('api');
  });

  test('selects local on local-only startup', () => {
    expect(chooseProvider(status(false, true, 'local'), null)).toBe('local');
  });

  test('returns null when no provider is available', () => {
    expect(chooseProvider(status(false, false, null), 'local')).toBeNull();
  });
});

test('analysisPayload includes the explicit provider', () => {
  expect(analysisPayload('Một vật rơi tự do.', 'local')).toEqual({
    problem: 'Một vật rơi tự do.',
    provider: 'local',
  });
});

test('provider preference storage is best-effort', () => {
  const blocked = {
    getItem: () => { throw new Error('blocked'); },
    setItem: () => { throw new Error('quota'); },
  };
  expect(readProviderPreference(blocked)).toBeNull();
  expect(() => saveProviderPreference(blocked, 'local')).not.toThrow();
});

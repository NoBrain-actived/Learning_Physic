import { describe, expect, it } from 'vitest';
import type { PhysicsResponse } from './types';
import { RequestGate, ownedRequest } from './app-state';

const response = { title: 'Cảnh', scene: null } as PhysicsResponse;

describe('request result ownership', () => {
  it('does not commit a response after the problem has changed', () => {
    const state = new RequestGate();
    state.edit('Một quả cầu rơi từ độ cao 20 mét.');
    const token = state.begin();
    state.edit('Một con lắc dao động điều hòa.');
    expect(state.commit(token!, response)).toBe(false);
    expect(state.result).toBeNull();
  });

  it('clears the active scene whenever the problem is edited', () => {
    const state = new RequestGate();
    state.edit('Một quả cầu rơi từ độ cao 20 mét.');
    const token = state.begin()!;
    expect(state.commit(token, response)).toBe(true);
    expect(state.result).toBe(response);
    state.edit('thay đổi');
    expect(state.result).toBeNull();
    expect(state.begin()).toBeNull();
  });

  it('drops a delayed completion that lost ownership while awaiting', async () => {
    const state = new RequestGate();
    state.edit('Một quả cầu rơi từ độ cao 20 mét.');
    const token = state.begin()!;
    let resolve!: (value: PhysicsResponse) => void;
    const delayed = new Promise<PhysicsResponse>((done) => { resolve = done; });
    const pending = ownedRequest(state, token, () => delayed);
    state.edit('Một con lắc dao động điều hòa.');
    resolve(response);
    expect(await pending).toBeNull();
  });
});


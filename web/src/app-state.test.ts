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

  it('only lets the newest load commit when the problem is unchanged', async () => {
    const state = new RequestGate();
    const first = state.snapshot();
    let resolve!: (value: PhysicsResponse) => void;
    const pending = ownedRequest(state, first, () => new Promise<PhysicsResponse>(done => { resolve = done; }));
    const second = state.snapshot();
    const saved = { ...response, title: 'New saved project', problem: 'Saved problem' };
    expect(state.commit(second, saved)).toBe(true);
    resolve(response);
    expect(await pending).toBeNull();
    expect(state.result).toBe(saved);
  });

  it('invalidates cancelled tokens even if the same problem is submitted again', () => {
    const state = new RequestGate();
    state.edit('A ball falls from a height of twenty metres.');
    const cancelled = state.begin()!;
    state.cancel();
    expect(state.commit(cancelled, response)).toBe(false);
    const retry = state.begin()!;
    expect(state.commit(retry, response)).toBe(true);
    expect(state.commit(cancelled, { ...response, title: 'Late cancellation result' })).toBe(false);
    expect(state.result).toBe(response);
  });

  it('does not start an operation whose token is already stale', async () => {
    const state = new RequestGate();
    const token = state.snapshot();
    state.cancel();
    let started = false;
    expect(await ownedRequest(state, token, async () => { started = true; return response; })).toBeNull();
    expect(started).toBe(false);
  });

  it('keeps the saved problem associated with a result and clears it for a demo', () => {
    const state = new RequestGate();
    state.edit('An unrelated problem was in the editor.');
    state.commit(state.snapshot(), { ...response, problem: 'The saved problem' });
    expect(state.resultProblem).toBe('The saved problem');
    state.commit(state.snapshot(), response, '');
    expect(state.resultProblem).toBe('');
  });
});


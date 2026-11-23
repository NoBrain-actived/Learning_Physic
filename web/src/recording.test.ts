import { describe, expect, it } from 'vitest';
import { startRecording, type RecorderLike, type StreamLike } from './recording';

class FakeRecorder implements RecorderLike {
  state = 'inactive';
  ondataavailable: ((event: { data: Blob }) => void) | null = null;
  onerror: (() => void) | null = null;
  onstop: (() => void) | null = null;
  throwOnStart = false;
  start(): void { if (this.throwOnStart) throw new Error('start failed'); this.state = 'recording'; }
  stop(): void { this.state = 'inactive'; this.onstop?.(); }
}

function fixture(recorder: FakeRecorder) {
  let tracksStopped = 0, restored = 0, succeeded = 0, failed = 0;
  const stream: StreamLike = { getTracks: () => [{ stop: () => { tracksStopped += 1; } }] };
  const session = startRecording({
    createStream: () => stream,
    createRecorder: () => recorder,
    mimeType: 'video/webm',
    onRestore: () => { restored += 1; },
    onSuccess: () => { succeeded += 1; },
    onFailure: () => { failed += 1; },
  });
  return { session, values: () => ({ tracksStopped, restored, succeeded, failed }) };
}

describe('recording lifecycle', () => {
  it('restores controls and tracks after a synchronous start failure', () => {
    const recorder = new FakeRecorder(); recorder.throwOnStart = true;
    const result = fixture(recorder);
    expect(result.session).toBeNull();
    expect(result.values()).toEqual({ tracksStopped: 1, restored: 1, succeeded: 0, failed: 1 });
  });

  it('finalizes an error once and never exports partial chunks after stop', () => {
    const recorder = new FakeRecorder();
    const result = fixture(recorder);
    recorder.ondataavailable?.({ data: new Blob(['partial']) });
    recorder.onerror?.();
    recorder.onstop?.();
    expect(result.values()).toEqual({ tracksStopped: 1, restored: 1, succeeded: 0, failed: 1 });
  });
});

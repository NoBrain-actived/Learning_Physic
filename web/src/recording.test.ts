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
    expect(recorder.state).toBe('inactive');
  });

  it('cancels an active recording without exporting or reporting an error', () => {
    const recorder = new FakeRecorder();
    const result = fixture(recorder);
    recorder.ondataavailable?.({ data: new Blob(['partial']) });
    const lateStop = recorder.onstop;
    const lateData = recorder.ondataavailable;
    result.session!.cancel();
    lateData?.({ data: new Blob(['late']) });
    lateStop?.();
    result.session!.cancel();
    expect(recorder.state).toBe('inactive');
    expect(result.session!.chunks).toHaveLength(1);
    expect(result.values()).toEqual({ tracksStopped: 1, restored: 1, succeeded: 0, failed: 0 });
  });

  it('restores the session if stopping the recorder throws', () => {
    const recorder = new FakeRecorder();
    recorder.stop = () => { throw new Error('stop failed'); };
    const result = fixture(recorder);
    result.session!.stop();
    expect(result.values()).toEqual({ tracksStopped: 1, restored: 1, succeeded: 0, failed: 1 });
  });

  it('does not return an active session when start reports an error synchronously', () => {
    const recorder = new FakeRecorder();
    recorder.start = () => { recorder.state = 'recording'; recorder.onerror?.(); };
    const result = fixture(recorder);
    expect(result.session).toBeNull();
    expect(recorder.state).toBe('inactive');
    expect(result.values()).toEqual({ tracksStopped: 1, restored: 1, succeeded: 0, failed: 1 });
  });

  it('exports the final data exactly once after a successful stop', async () => {
    const recorder = new FakeRecorder();
    let exported: Blob | undefined;
    const session = startRecording({
      createStream: () => ({ getTracks: () => [] }), createRecorder: () => recorder,
      mimeType: 'video/webm', onRestore: () => {}, onFailure: () => {},
      onSuccess: blob => { exported = blob; },
    })!;
    recorder.ondataavailable?.({ data: new Blob(['complete']) });
    session.stop();
    expect(await exported?.text()).toBe('complete');
    expect(exported?.type).toBe('video/webm');
  });
});

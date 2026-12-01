export interface StreamLike { getTracks(): Array<{ stop(): void }> }
export interface RecorderLike {
  state: string;
  ondataavailable: ((event: { data: Blob }) => void) | null;
  onerror: (() => void) | null;
  onstop: (() => void) | null;
  start(): void;
  stop(): void;
}

export interface RecordingSession { recorder: RecorderLike; chunks: Blob[]; stop(): void; cancel(): void }

export function startRecording(options: {
  createStream(): StreamLike;
  createRecorder(stream: StreamLike): RecorderLike;
  mimeType: string;
  onRestore(): void;
  onSuccess(blob: Blob): void;
  onFailure(): void;
}): RecordingSession | null {
  let stream: StreamLike | null = null;
  let recorder: RecorderLike | null = null;
  let finalized = false;
  const chunks: Blob[] = [];
  const finish = (outcome: 'success' | 'failure' | 'cancelled') => {
    if (finalized) return;
    finalized = true;
    if (recorder) {
      recorder.ondataavailable = recorder.onerror = recorder.onstop = null;
      if (recorder.state !== 'inactive') { try { recorder.stop(); } catch { /* Tracks still need releasing. */ } }
    }
    stream?.getTracks().forEach((track) => { try { track.stop(); } catch { /* Release the remaining tracks. */ } });
    options.onRestore();
    if (outcome === 'success' && chunks.length) options.onSuccess(new Blob(chunks, { type: options.mimeType }));
    else if (outcome !== 'cancelled') options.onFailure();
  };
  try {
    stream = options.createStream();
    recorder = options.createRecorder(stream);
    recorder.ondataavailable = (event: { data: Blob }) => { if (!finalized && event.data.size) chunks.push(event.data); };
    recorder.onerror = () => finish('failure');
    recorder.onstop = () => finish('success');
    recorder.start();
    if (finalized) return null;
    return {
      recorder, chunks,
      stop: () => {
        if (finalized || recorder?.state === 'inactive') return;
        try { recorder?.stop(); } catch { finish('failure'); }
      },
      cancel: () => finish('cancelled'),
    };
  } catch {
    finish('failure');
    return null;
  }
}

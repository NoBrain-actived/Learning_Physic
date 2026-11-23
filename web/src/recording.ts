export interface StreamLike { getTracks(): Array<{ stop(): void }> }
export interface RecorderLike {
  state: string;
  ondataavailable: ((event: { data: Blob }) => void) | null;
  onerror: (() => void) | null;
  onstop: (() => void) | null;
  start(): void;
  stop(): void;
}

export interface RecordingSession { recorder: RecorderLike; chunks: Blob[] }

export function startRecording(options: {
  createStream(): StreamLike;
  createRecorder(stream: StreamLike): RecorderLike;
  mimeType: string;
  onRestore(): void;
  onSuccess(blob: Blob): void;
  onFailure(): void;
}): RecordingSession | null {
  let stream: StreamLike | null = null;
  let finalized = false;
  const chunks: Blob[] = [];
  const finish = (success: boolean) => {
    if (finalized) return;
    finalized = true;
    stream?.getTracks().forEach((track) => track.stop());
    options.onRestore();
    if (success && chunks.length) options.onSuccess(new Blob(chunks, { type: options.mimeType }));
    else options.onFailure();
  };
  try {
    stream = options.createStream();
    const recorder = options.createRecorder(stream);
    recorder.ondataavailable = (event: { data: Blob }) => { if (event.data.size) chunks.push(event.data); };
    recorder.onerror = () => finish(false);
    recorder.onstop = () => finish(true);
    recorder.start();
    return { recorder, chunks };
  } catch {
    finish(false);
    return null;
  }
}

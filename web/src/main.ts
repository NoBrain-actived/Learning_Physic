import './style.css';
import { RequestGate, ownedRequest, type RequestToken } from './app-state';
import { startRecording, type RecorderLike } from './recording';
import { PhysicsRenderer } from './renderer';
import { analysisPayload, chooseProvider, readProviderPreference, saveProviderPreference, type ProviderId, type ProviderStatus } from './provider';
import type { PhysicsResponse } from './types';

const element = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
const problem = element<HTMLTextAreaElement>('problem');
const form = element<HTMLFormElement>('problem-form');
const canvas = element<HTMLCanvasElement>('simulation');
const timeline = element<HTMLInputElement>('timeline');
const speed = element<HTMLSelectElement>('speed');
const renderer = new PhysicsRenderer(canvas);
const gate = new RequestGate();
let current: PhysicsResponse | null = null;
let request: AbortController | null = null;
let playing = false;
let time = 0;
let previous = 0;
let toastTimer = 0;
let recording: { recorder: RecorderLike; start: number; duration: number } | null = null;
let providerStatus: ProviderStatus | null = null;
let selectedProvider: ProviderId | null = null;
const providerInputs = [...document.querySelectorAll<HTMLInputElement>('input[name="provider"]')];

const emptyResponse = (): PhysicsResponse => ({ title: '', summary: '', analysis: { givens: [], questions: [], principles: [], calculations: [], answers: [], visualPlan: [] }, assumptions: [], warnings: [], prompt: '', scene: null, source: 'demo' });

function toast(message: string): void {
  const node = element('toast');
  node.textContent = message;
  node.hidden = false;
  window.clearTimeout(toastTimer);
  toastTimer = window.setTimeout(() => { node.hidden = true; }, 4200);
}

function setPlaying(value: boolean): void {
  playing = value;
  element('play').textContent = value ? 'Ⅱ' : '▶';
  element('play').setAttribute('aria-label', value ? 'Tạm dừng mô phỏng' : 'Phát mô phỏng');
}

function updateControls(): void {
  const ready = Boolean(current?.scene);
  for (const id of ['play', 'reset', 'timeline', 'speed', 'save-image', 'record-video', 'copy-prompt']) {
    (element(id) as HTMLButtonElement | HTMLInputElement | HTMLSelectElement).disabled = !ready || Boolean(recording) || Boolean(request);
  }
  element<HTMLButtonElement>('generate').disabled = Boolean(request) || Boolean(recording);
  element<HTMLButtonElement>('demo').disabled = Boolean(request) || Boolean(recording);
  problem.disabled = Boolean(recording);
  for (const input of providerInputs) {
    const provider = input.value as ProviderId;
    input.disabled = Boolean(request) || Boolean(recording) || !providerStatus?.providers[provider].available;
  }
}

function renderProviderControls(): void {
  for (const input of providerInputs) input.checked = input.value === selectedProvider;
  const available = providerStatus && (providerStatus.providers.api.available || providerStatus.providers.local.available);
  element('connection-dot').classList.toggle('online', Boolean(available));
  if (!providerStatus || !selectedProvider) {
    element('provider-help').textContent = 'Chưa có nguồn AI khả dụng. Bạn vẫn có thể mở cảnh mẫu.';
    element('connection-label').textContent = 'Chế độ mẫu · chưa cấu hình AI';
  } else {
    const info = providerStatus.providers[selectedProvider];
    const label = selectedProvider === 'api' ? 'API' : 'Local';
    element('provider-help').textContent = `${label} đang được chọn${info.model ? ` · ${info.model}` : ''}.`;
    element('connection-label').textContent = `${label} sẵn sàng${info.model ? ` · ${info.model}` : ''}`;
  }
  for (const provider of ['api', 'local'] as const) {
    const option = document.querySelector<HTMLElement>(`[data-provider="${provider}"]`);
    option?.classList.toggle('unavailable', !providerStatus?.providers[provider].available);
    const input = providerInputs.find((item) => item.value === provider);
    if (option && input) option.title = input.disabled && !providerStatus?.providers[provider].available ? 'Nguồn này chưa được cấu hình.' : '';
  }
  updateControls();
}

function clearScene(message: string): void {
  current = null;
  time = 0;
  timeline.value = '0';
  setPlaying(false);
  renderer.load(emptyResponse());
  element('scene-source').textContent = 'CHƯA CÓ CẢNH HỢP LỆ';
  element('scene-title').textContent = 'Chưa có cảnh cho đề hiện tại';
  element('scene-caption').textContent = message;
  element('analysis-title').textContent = 'Chưa có phân tích';
  element('analysis-summary').textContent = message;
  list('givens', []);
  list('calculations', []);
  list('answers', []);
  element('notes').replaceChildren();
  updateControls();
}

function list(id: string, values: string[]): void {
  const target = element<HTMLUListElement>(id);
  target.replaceChildren(...(values.length ? values : ['Chưa có dữ liệu.']).map((text) => {
    const item = document.createElement('li');
    item.textContent = text;
    return item;
  }));
}

function showResult(response: PhysicsResponse): void {
  current = response;
  time = 0;
  renderer.load(response);
  setPlaying(Boolean(response.scene));
  element('scene-title').textContent = response.title;
  element('scene-caption').textContent = response.scene ? response.scene.caption || 'Hình minh họa trên mặt phẳng XY.' : 'Kết quả này không có hình minh họa.';
  element('scene-source').textContent = !response.scene ? 'PHÂN TÍCH · KHÔNG CÓ HÌNH' : response.source === 'demo' ? 'HÌNH 2D MẪU · KHÔNG TỐN API' : `HÌNH 2D · ${response.providerModel || 'AI'}`;
  element('analysis-title').textContent = response.title;
  element('analysis-summary').textContent = response.summary;
  list('givens', response.analysis.givens);
  list('calculations', [...response.analysis.principles, ...response.analysis.calculations]);
  list('answers', response.analysis.answers);
  const notes = element('notes');
  notes.replaceChildren(...[...response.assumptions.map((text) => `Giả định: ${text}`), ...response.warnings.map((text) => `Lưu ý: ${text}`)].map((text) => {
    const item = document.createElement('p'); item.textContent = text; return item;
  }));
  element('run-status').textContent = response.source === 'demo' ? 'Đang dùng cảnh mẫu đã được kiểm tra.' : `Đã kiểm tra JSON${response.providerModel ? ` · ${response.providerModel}` : ''}.`;
  updateControls();
}

async function fetchScene(url: string, token: RequestToken, options?: RequestInit): Promise<void> {
  request?.abort();
  const controller = new AbortController();
  request = controller;
  updateControls();
  element('run-status').textContent = 'Đang dựng đặc tả cảnh…';
  try {
    const owned = await ownedRequest(gate, token, async () => {
      const response = await fetch(url, { ...options, signal: controller.signal });
      const data = await response.json() as PhysicsResponse & { error?: string };
      return { response, data };
    });
    if (!owned) return;
    const { response, data } = owned;
    if (!response.ok) throw new Error(data.error || 'Máy chủ không trả cảnh hợp lệ.');
    if (gate.commit(token, data)) showResult(data);
  } catch (error) {
    if (!gate.owns(token)) return;
    if ((error as Error).name !== 'AbortError') {
      const message = (error as Error).message;
      clearScene(message);
      element('run-status').textContent = message;
      toast(message);
    }
  } finally {
    if (request === controller) request = null;
    updateControls();
  }
}

problem.addEventListener('input', () => {
  request?.abort(); request = null;
  gate.edit(problem.value);
  element('char-count').textContent = `${problem.value.length} / 6000`;
  clearScene('Đề đã thay đổi. Hãy phân tích lại để tạo cảnh mới.');
  element('run-status').textContent = 'Đề đã thay đổi; kết quả cũ đã được xóa.';
});

form.addEventListener('submit', (event) => {
  event.preventDefault();
  if (!selectedProvider) { toast('Chưa có nguồn AI khả dụng. Hãy kiểm tra cấu hình máy chủ.'); return; }
  gate.edit(problem.value);
  const token = gate.begin();
  if (!token) { toast('Hãy nhập đề bài từ 15 đến 6.000 ký tự.'); problem.focus(); return; }
  const provider = selectedProvider;
  void fetchScene('/api/analyze', token, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(analysisPayload(token.problem, provider)) });
});

for (const input of providerInputs) {
  input.addEventListener('change', () => {
    if (!input.checked || input.disabled) return;
    selectedProvider = input.value as ProviderId;
    saveProviderPreference(localStorage, selectedProvider);
    renderProviderControls();
  });
}

element('demo').addEventListener('click', () => { void fetchScene('/api/demo', gate.snapshot()); });
element('play').addEventListener('click', () => setPlaying(!playing));
element('reset').addEventListener('click', () => { time = 0; });
timeline.addEventListener('input', () => { if (current?.scene) time = Number(timeline.value) / 1000 * current.scene.duration; });

element('copy-prompt').addEventListener('click', async () => {
  if (!current?.prompt) return;
  try { await navigator.clipboard.writeText(current.prompt); toast('Đã sao chép prompt dựng cảnh.'); }
  catch { toast('Trình duyệt không cho phép truy cập clipboard.'); }
});

element('save-image').addEventListener('click', () => {
  renderer.renderAt(time);
  canvas.toBlob((blob) => {
    if (!blob) return;
    download(blob, 'physics-studio.png');
    toast('Đã xuất ảnh PNG của khung hiện tại.');
  }, 'image/png');
});

element('record-video').addEventListener('click', () => {
  if (!current?.scene || !canvas.captureStream || !window.MediaRecorder) { toast('Trình duyệt này chưa hỗ trợ ghi WebM.'); return; }
  const mime = ['video/webm;codecs=vp9', 'video/webm;codecs=vp8', 'video/webm'].find((type) => MediaRecorder.isTypeSupported(type));
  if (!mime) { toast('Không tìm thấy bộ mã hóa WebM phù hợp.'); return; }
  const oldTime = time, wasPlaying = playing, duration = current.scene.duration;
  time = 0; setPlaying(false); updateControls();
  const session = startRecording({
    createStream: () => canvas.captureStream(60),
    createRecorder: (stream) => new MediaRecorder(stream as MediaStream, { mimeType: mime, videoBitsPerSecond: 6_000_000 }) as unknown as RecorderLike,
    mimeType: mime,
    onRestore: () => { recording = null; time = oldTime; setPlaying(wasPlaying); updateControls(); },
    onSuccess: (blob) => { download(blob, 'physics-studio.webm'); toast('Đã xuất video WebM.'); },
    onFailure: () => toast('Ghi video thất bại.'),
  });
  if (session) { recording = { recorder: session.recorder, start: performance.now(), duration }; updateControls(); toast('Đang ghi toàn bộ chuyển động từ đầu.'); }
});

function download(blob: Blob, filename: string): void {
  const url = URL.createObjectURL(blob);
  const anchor = document.createElement('a');
  anchor.href = url; anchor.download = filename; anchor.click();
  window.setTimeout(() => URL.revokeObjectURL(url), 30_000);
}

function frame(now: number): void {
  const delta = previous ? Math.min((now - previous) / 1000, 0.1) : 0;
  previous = now;
  if (recording) {
    time = Math.min((now - recording.start) / 1000, recording.duration);
    if (time >= recording.duration && recording.recorder.state === 'recording') recording.recorder.stop();
  } else if (playing && current?.scene) time = (time + delta * Number(speed.value)) % current.scene.duration;
  renderer.renderAt(time);
  if (current?.scene) timeline.value = String(time / current.scene.duration * 1000);
  element('time').textContent = `${time.toFixed(2)} s`;
  requestAnimationFrame(frame);
}

new ResizeObserver(() => renderer.resize()).observe(canvas.parentElement!);
requestAnimationFrame(frame);
updateControls();
fetch('/api/status').then((response) => response.json()).then((status: ProviderStatus) => {
  providerStatus = status;
  selectedProvider = chooseProvider(status, readProviderPreference(localStorage));
  if (selectedProvider) saveProviderPreference(localStorage, selectedProvider);
  renderProviderControls();
}).catch(() => {
  element('provider-help').textContent = 'Không đọc được trạng thái nguồn AI.';
  element('connection-label').textContent = 'Không kết nối được Rust server';
  updateControls();
});
void fetchScene('/api/demo', gate.snapshot());


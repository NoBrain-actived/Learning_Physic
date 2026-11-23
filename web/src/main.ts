import './style.css';
import { RequestGate } from './app-state';
import { PhysicsRenderer } from './renderer';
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
let recording: { recorder: MediaRecorder; start: number; duration: number; oldTime: number; wasPlaying: boolean; chunks: Blob[]; stream: MediaStream } | null = null;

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
  element('scene-caption').textContent = response.scene?.caption || 'Không có cảnh động cho kết quả này.';
  element('scene-source').textContent = response.source === 'demo' ? 'CẢNH MẪU · KHÔNG TỐN API' : 'CẢNH MỚI · DO AI ĐẶC TẢ';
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

async function fetchScene(url: string, options?: RequestInit): Promise<void> {
  request?.abort();
  const controller = new AbortController();
  request = controller;
  updateControls();
  element('run-status').textContent = 'Đang dựng đặc tả cảnh…';
  try {
    const response = await fetch(url, { ...options, signal: controller.signal });
    const data = await response.json() as PhysicsResponse & { error?: string };
    if (!response.ok) throw new Error(data.error || 'Máy chủ không trả cảnh hợp lệ.');
    if (url === '/api/demo') showResult(data);
    else {
      const token = gate.begin();
      if (token && gate.commit(token, data)) showResult(data);
    }
  } catch (error) {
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
  gate.edit(problem.value);
  const token = gate.begin();
  if (!token) { toast('Hãy nhập đề bài từ 15 đến 6.000 ký tự.'); problem.focus(); return; }
  void fetchScene('/api/analyze', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ problem: token.problem }) });
});

element('demo').addEventListener('click', () => { void fetchScene('/api/demo'); });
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
  const stream = canvas.captureStream(60);
  const recorder = new MediaRecorder(stream, { mimeType: mime, videoBitsPerSecond: 6_000_000 });
  const state = { recorder, start: performance.now(), duration: current.scene.duration, oldTime: time, wasPlaying: playing, chunks: [] as Blob[], stream };
  recording = state;
  time = 0; setPlaying(false); updateControls();
  recorder.ondataavailable = (event) => { if (event.data.size) state.chunks.push(event.data); };
  recorder.onerror = () => { restoreRecording(state); toast('Ghi video thất bại.'); };
  recorder.onstop = () => {
    const blob = state.chunks.length ? new Blob(state.chunks, { type: mime }) : null;
    restoreRecording(state);
    if (blob) { download(blob, 'physics-studio.webm'); toast('Đã xuất video WebM.'); }
  };
  recorder.start();
  toast('Đang ghi toàn bộ chuyển động từ đầu.');
});

function restoreRecording(state: NonNullable<typeof recording>): void {
  if (recording !== state) return;
  recording = null;
  state.stream.getTracks().forEach((track) => track.stop());
  time = state.oldTime;
  setPlaying(state.wasPlaying);
  updateControls();
}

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
fetch('/api/status').then((response) => response.json()).then((status: { ai: boolean; model: string }) => {
  element('connection-dot').classList.toggle('online', status.ai);
  element('connection-label').textContent = status.ai ? `AI sẵn sàng · ${status.model}` : 'Chế độ mẫu · chưa cấu hình AI';
}).catch(() => { element('connection-label').textContent = 'Không kết nối được Rust server'; });
void fetchScene('/api/demo');


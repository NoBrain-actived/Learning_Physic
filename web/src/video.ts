import './style.css';
import './shell';
import { chooseProvider, readProviderPreference, saveProviderPreference, type ProviderStatus, type ProviderId } from './provider';
import { activeVideo, PreviewChannel, previewDocument, queuedForAi, readyVideo, readVideoJob, readVideoProject, validVideoId, validSnapshot, type VideoJob } from './video-state';
import type { VideoDepth } from './video-depth';
const el = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
const frame = el<HTMLIFrameElement>('video-preview');
const radios = [...document.querySelectorAll<HTMLInputElement>('input[name="provider"]')];
let job: VideoJob | null = null, status: ProviderStatus | null = null;
let busy = false, generating = false, playing = false, time = 0, previous = 0, revision = 0;
let previewId = '', shownJobId = '', previewReady = false, depthMode = false, depthLoading = false;
let depth: VideoDepth | null = null, request: AbortController | null = null;
let pollTimer = 0, snapshotTime = 0, libraryRevision = 0, previewTimer = 0, animation = 0, previewLoadingId = '';
let previewChannel: PreviewChannel | null = null, suspended = false;
function message(text: string): void { el('video-status').textContent = text; }
function controls(): void {
  el<HTMLInputElement>('video-use-3d').disabled=busy;
  el<HTMLButtonElement>('create-video').disabled = busy || !radios.some(x => x.checked);
  el<HTMLButtonElement>('demo-video').disabled = busy;
  el<HTMLTextAreaElement>('video-problem').disabled = generating;
  for (const input of radios) input.disabled = busy || !status?.providers[input.value as ProviderId]?.available;
  el<HTMLButtonElement>('render-mp4').disabled = busy || !job || !readyVideo(job.status) || !previewReady;
  el<HTMLButtonElement>('export-video').disabled = !job || !previewReady;
  el<HTMLButtonElement>('svg-depth').disabled = !previewReady || depthLoading;
  el('svg-depth').textContent = depthLoading ? 'Đang mở tấm nổi…' : depthMode ? 'Trở về 2D' : 'Xem tấm nổi 3D';
  el('svg-depth').setAttribute('aria-pressed', String(depthMode));
  const cancel = el<HTMLButtonElement>('cancel-video'); cancel.hidden = !busy || !job || !activeVideo(job.status);
  cancel.disabled = false;
  for (const id of ['video-play', 'video-reset', 'video-timeline', 'video-speed']) (el(id) as HTMLInputElement).disabled = !previewReady;
  el('video-play').textContent = playing ? 'Ⅱ' : '▶';
  el('video-play').setAttribute('aria-label', playing ? 'Tạm dừng video' : 'Phát video');
  el<HTMLInputElement>('import-video').disabled = busy;
}
async function jsonApi(url: string, options: RequestInit = {}, signal?: AbortSignal): Promise<unknown> {
  const response = await fetch(url, { ...options, signal, cache: 'no-store' });
  const data = await response.json() as { error?: string };
  if (!response.ok) throw new Error(data.error || 'Máy chủ không phản hồi hợp lệ.');
  return data;
}
async function getJob(url: string, options: RequestInit = {}, signal?: AbortSignal): Promise<VideoJob> {
  return readVideoJob(await jsonApi(url, options, signal));
}
const postOptions = (body?: unknown): RequestInit => ({ method: 'POST', headers: { 'content-type': 'application/json' }, body: body === undefined ? undefined : JSON.stringify(body) });
function setDepth(active: boolean): void {
  depthMode = active; depth?.setActive(active); el('video-depth-canvas').hidden = !active;
  frame.hidden = !previewId || active;
  frame.style.visibility = 'visible';
  controls();
}
function depthFailed(): void { setDepth(false); message('Không hiển thị được tấm nổi 3D. Bản SVG 2D vẫn sử dụng được.'); }
function begin(clear: boolean): number {
  if (suspended) return revision;
  revision++; request?.abort(); request = new AbortController();
  clearTimeout(pollTimer); clearTimeout(previewTimer); previewChannel?.dispose(); previewChannel = null; previewLoadingId = ''; playing = false; setDepth(false);
  if (clear) {
    job = null; previewId = ''; shownJobId = ''; previewReady = false; frame.srcdoc = ''; frame.hidden = true;
    el('preview-empty').hidden = false; time = 0;
    el('download-mp4').hidden = true;
  }
  return revision;
}
function show(current: VideoJob): void {
  el('video-title').textContent = current.title; el('video-summary').textContent = current.summary;
  el('video-source').textContent = current.provider === 'demo' ? 'MẪU · KHÔNG TỐN API'
    : current.provider === 'import' || current.provider === 'saved' ? 'PROJECT ĐÃ LƯU · KHÔNG GỌI AI' : `${current.provider.toUpperCase()} · ${current.model}`;
  el('video-storyboard').replaceChildren(...current.storyboard.map(text => { const li = document.createElement('li'); li.textContent = text; return li; }));
  el('video-warnings').replaceChildren(...current.warnings.map(text => { const p = document.createElement('p'); p.textContent = text; return p; }));
  if (shownJobId !== current.id) {
    shownJobId = current.id;
    if (typeof current.problem === 'string') el<HTMLTextAreaElement>('video-problem').value = current.problem;
  }
  const download = el<HTMLAnchorElement>('download-mp4');
  download.hidden = current.status !== 'complete';
  if (current.status === 'complete') download.href = `/api/videos/${current.id}/file`;
}
async function preview(current: VideoJob, version: number): Promise<void> {
  if (previewId === current.id || previewLoadingId === current.id) return;
  previewLoadingId = current.id;
  try {
    const response = await fetch(`/api/videos/${current.id}/preview`, { signal: request?.signal, cache: 'no-store' });
    if (!response.ok) throw new Error('Không tải được bản xem trước. Mở lại project để thử lại.');
    const html = await response.text(); if (version !== revision || suspended) return;
    previewId = current.id; previewReady = false; time = 0; playing = false;
    const channel = new PreviewChannel(crypto.randomUUID(), value => {
    if (channel !== previewChannel || version !== revision || suspended) return;
    if (!value || typeof value !== 'object') return;
    const data = value as Record<string, unknown>;
    if (data.type === 'physics-ready') {
      clearTimeout(previewTimer); previewReady = data.valid === true;
      if (!previewReady) message(`Animation không chạy: ${String(data.reason || 'Lỗi timeline').slice(0, 240)}.`);
      controls();
    }
    if (data.type === 'physics-snapshot' && depthMode) {
      if (validSnapshot(data.svg)) depth?.snapshot(data.svg); else depthFailed();
    }
    if (data.type === 'physics-snapshot-error' && depthMode) depthFailed();
    });
    previewChannel?.dispose(); previewChannel = channel;
    frame.srcdoc = previewDocument(html, channel.token, current.duration);
    frame.hidden = false; el('preview-empty').hidden = true;
    previewTimer = window.setTimeout(() => {
      if (version === revision && channel === previewChannel && !previewReady) { message('Animation chưa tải được timeline. Mở lại project để thử lại.'); controls(); }
    }, 12000);
  } finally { if (version === revision && previewLoadingId === current.id) previewLoadingId = ''; }
}
function schedulePoll(version: number): void { clearTimeout(pollTimer); pollTimer = window.setTimeout(() => void poll(version), 1500); }
async function poll(version: number): Promise<void> {
  if (version !== revision || !job) return;
  try {
    const next = await getJob(`/api/videos/${job.id}`, {}, request?.signal); if (version !== revision) return;
    job = next; busy = activeVideo(next.status); generating = next.status === 'generating' || queuedForAi(next);
    if (activeVideo(next.status)) {
      message(next.status === 'generating' ? ({ ANALYZE: 'Bước 1/3 · Phân tích đề…', GENERATE: 'Bước 2/3 · Dựng animation…', REVIEW: 'Bước 3/3 · Kiểm tra và sửa…' }[next.stage || ''] || 'Đang chờ lượt hoặc biên soạn SVG…')
        : queuedForAi(next) ? 'Đang chờ lượt AI…' : next.status === 'queued' ? 'Đang chờ lượt render…' : 'Đang render MP4 bằng HyperFrames…');
      schedulePoll(version);
    }
    if (readyVideo(next.status) || (next.status === 'queued' && !queuedForAi(next)) || next.status === 'rendering') {
      show(next); await preview(next, version); if (version !== revision) return;
    }
    if (next.status === 'ready') message(next.error || 'Project đã lưu. Bản xem trước sẵn sàng; mở lại không gọi AI.');
    if (next.status === 'complete') message('MP4 sẵn sàng để tải. Project đã được khôi phục.');
    if (next.status === 'render_failed' || next.status === 'failed') message(next.error || 'Tác vụ thất bại. Project đã lưu vẫn giữ nguyên.');
    if (next.status === 'cancelled') message('Đã hủy tạo video. Không tự gửi lại yêu cầu AI.');
    if (!activeVideo(next.status)) void refreshLibrary();
  } catch (error) {
    if (version !== revision || (error as Error).name === 'AbortError') return;
    busy = false; generating = false;
    message(`${(error as Error).message} Mở lại project trong thư viện để kiểm tra trạng thái; không tự tạo lại.`);
  } finally { if (version === revision) controls(); }
}
async function create(demo: boolean): Promise<void> {
  if (busy) return;
  const version = begin(true); busy = true; generating = true; controls(); message(demo ? 'Đang mở mẫu…' : 'Đang gửi yêu cầu tạo SVG…');
  try {
    const current = await getJob(demo ? '/api/videos/demo' : '/api/videos', postOptions(demo ? undefined : { problem: el<HTMLTextAreaElement>('video-problem').value, provider: radios.find(x => x.checked)?.value }), request?.signal);
    if (version !== revision) return; job = current;
    history.replaceState(null, '', `?video=${encodeURIComponent(current.id)}`); await poll(version);
  } catch (error) { if (version !== revision) return; message((error as Error).message); busy = false; generating = false; controls(); }
}
async function openVideo(id: string): Promise<void> {
  if (!validVideoId(id) || busy || suspended) return;
  const version = begin(true); busy = true; controls(); message('Đang mở project đã lưu; không gọi AI…');
  try {
    const current = await getJob(`/api/videos/${id}`, {}, request?.signal); if (version !== revision) return;
    job = current; history.replaceState(null, '', `?video=${encodeURIComponent(id)}`); await poll(version);
  } catch (error) { if (version !== revision) return; busy = false; message((error as Error).message); controls(); }
}
async function refreshLibrary(): Promise<void> {
  if (suspended) return;
  const version = ++libraryRevision, list = el('video-library-list');
  try {
    const value = await jsonApi('/api/videos'); if (version !== libraryRevision) return;
    if (!Array.isArray(value)) throw new Error('Thư viện trả dữ liệu không hợp lệ.');
    const buttons = value.slice(0, 200).flatMap((item: unknown) => {
      if (!item || typeof item !== 'object') return [];
      const v = item as Record<string, unknown>; if (!validVideoId(v.id) || typeof v.title !== 'string') return [];
      const button = document.createElement('button'); button.type = 'button'; button.textContent = v.title;
      const id = v.id; button.addEventListener('click', () => { if (busy) message('Hãy đợi hoặc hủy tác vụ hiện tại trước khi mở project.'); else void openVideo(id); });
      return [button];
    });
    if (buttons.length) list.replaceChildren(...buttons); else list.textContent = 'Chưa có project SVG. Tạo mẫu hoặc mở project JSON.';
  } catch { if (version === libraryRevision) list.textContent = 'Không tải được thư viện. Bấm Làm mới để thử lại.'; }
}
el('video-form').addEventListener('submit', event => { event.preventDefault(); void create(false); });
el('video-use-3d').addEventListener('change',()=>{
  if(busy||!el<HTMLInputElement>('video-use-3d').checked)return;
  try{sessionStorage.setItem('physics-blender-problem',el<HTMLTextAreaElement>('video-problem').value);}catch{message('Không lưu tạm được đề. Bạn có thể nhập lại trong viewer 3D.');}
  location.assign('/?mode=3d');
});
el('demo-video').addEventListener('click', () => void create(true));
el('refresh-videos').addEventListener('click', () => void refreshLibrary());
el('render-mp4').addEventListener('click', async () => {
  if (!job || busy || suspended || !readyVideo(job.status) || !previewReady) return; const version = revision, id = job.id; busy = true; controls();
  try {
    await jsonApi(`/api/videos/${id}/render`, postOptions(), request?.signal);
    if (version !== revision || !job || job.id !== id) return; job.status = 'queued'; controls(); await poll(version);
  } catch (error) { if (version !== revision) return; busy = false; message((error as Error).message); controls(); }
});
el('cancel-video').addEventListener('click', async () => {
  if (!job || !activeVideo(job.status)) return; const version = revision;
  el<HTMLButtonElement>('cancel-video').disabled = true; message('Đang yêu cầu dừng tác vụ…');
  try { await jsonApi(`/api/videos/${job.id}/cancel`, postOptions()); if (version === revision) schedulePoll(version); }
  catch (error) { if (version === revision) { message((error as Error).message); schedulePoll(version); } }
});
el('export-video').addEventListener('click', async () => {
  if (!job || suspended) return; const current = job, version = revision;
  try {
    const value = await jsonApi(`/api/videos/${current.id}/project`);
    if (version !== revision || job?.id !== current.id || suspended) return;
    const url = URL.createObjectURL(new Blob([JSON.stringify(value, null, 2)], { type: 'application/json' }));
    const a = document.createElement('a'); a.href = url; a.download = `svg-project-${current.id}.json`; a.click();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
  } catch (error) { message((error as Error).message); }
});
el('import-video').addEventListener('change', async event => {
  const input = event.target as HTMLInputElement, file = input.files?.[0]; if (!file || busy || suspended) { input.value = ''; return; }
  const version = begin(true); busy = true; controls(); message('Đang kiểm tra project SVG; không gọi AI…');
  try {
    if (file.size > 250_000) throw new Error('Project vượt giới hạn 250 KB.');
    const value = readVideoProject(JSON.parse(await file.text()));
    const current = await getJob('/api/videos/import', postOptions(value), request?.signal);
    if (version !== revision) return; job = current;
    history.replaceState(null, '', `?video=${current.id}`); await poll(version);
  } catch (error) { if (version !== revision) return; message((error as Error).message); busy = false; controls(); }
  finally { input.value = ''; }
});
el('svg-depth').addEventListener('click', async () => {
  if (!previewReady || depthLoading) return;
  if (depthMode) { setDepth(false); return; }
  const version = revision; depthLoading = true; controls();
  try {
    if (!depth) { const module = await import('./video-depth'); if (version !== revision) return; depth = new module.VideoDepth(el<HTMLCanvasElement>('video-depth-canvas'), depthFailed); }
    if (version === revision) { setDepth(true); message('Tấm nổi 3D giữ nguyên SVG; không tái tạo hình học. MP4 vẫn xuất bản 2D.'); }
  } catch { if (version === revision) depthFailed(); }
  finally { depthLoading = false; controls(); }
});
el('video-play').addEventListener('click', () => { if (!previewReady || !job) return; if (time >= job.duration) time = 0; playing = !playing; controls(); });
el('video-reset').addEventListener('click', () => { time = 0; playing = false; controls(); });
el('video-timeline').addEventListener('input', () => { if (job) time = Number(el<HTMLInputElement>('video-timeline').value) / 1000 * job.duration; });
for (const input of radios) input.addEventListener('change', () => { try { saveProviderPreference(localStorage, input.value as ProviderId); } catch {} controls(); });
function tick(now: number): void {
  if (suspended) return;
  const delta = previous ? Math.min((now - previous) / 1000, .1) : 0; previous = now;
  if (!document.hidden && job && previewReady) {
    if (playing) { time = Math.min(job.duration, time + delta * Number(el<HTMLSelectElement>('video-speed').value)); if (time === job.duration) { playing = false; controls(); } }
    previewChannel?.send({ type: 'physics-time', time });
    if (depthMode && now - snapshotTime > 100) { snapshotTime = now; previewChannel?.send({ type: 'physics-snapshot' }); }
    el<HTMLOutputElement>('video-time').value = `${time.toFixed(1)} s`;
    el<HTMLInputElement>('video-timeline').value = String(time / job.duration * 1000);
  }
  animation = requestAnimationFrame(tick);
}
const resizeObserver = new ResizeObserver(() => { frame.style.transform = `scale(${el('preview-shell').clientWidth / 1280})`; });
resizeObserver.observe(el('preview-shell'));
window.addEventListener('message', event => {
  const version = revision;
  const source = frame.contentWindow;
  if (!source || !previewChannel?.connect(event, source)) return;
  previewChannel?.send({ type: 'physics-time', time });
  if (version === revision) controls();
});
document.addEventListener('visibilitychange', () => { previous = 0; depth?.setActive(depthMode && !document.hidden); });
window.addEventListener('pagehide', event => {
  suspended = true; revision++; libraryRevision++; request?.abort(); request = null;
  busy = false; generating = false;
  cancelAnimationFrame(animation); resizeObserver.disconnect();
  clearTimeout(pollTimer); clearTimeout(previewTimer); previewChannel?.dispose(); previewChannel = null; previewLoadingId = '';
  depth?.setActive(false); if (!event.persisted) { depth?.dispose(); depth = null; }
});
window.addEventListener('pageshow', event => {
  if (!event.persisted) return;
  suspended = false; previous = 0; resizeObserver.observe(el('preview-shell')); animation = requestAnimationFrame(tick);
  if (job) void openVideo(job.id); else void refreshLibrary();
});
void jsonApi('/api/status').then(value => {
  const data = value as ProviderStatus; if (!data.providers?.api || !data.providers?.local) throw new Error(); status = data;
  let saved: string | null = null; try { saved = readProviderPreference(localStorage); } catch {}
  const selected = chooseProvider(data, saved);
  for (const input of radios) { input.checked = input.value === selected; const info = data.providers[input.value as ProviderId]; el(`${input.value}-model`).textContent = info.available ? info.model ?? 'AI' : 'Chưa cấu hình'; }
  if (data.pipeline?.message && !job && !busy) message(data.pipeline.message); controls();
}).catch(() => { if (!job && !busy) message('Không đọc được trạng thái AI. Vẫn có thể mở mẫu hoặc project đã lưu.'); controls(); });
controls(); requestAnimationFrame(tick); void refreshLibrary();
const requested = new URLSearchParams(location.search).get('video'); if (validVideoId(requested)) void openVideo(requested);

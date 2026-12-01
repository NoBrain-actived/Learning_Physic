import {SimulationPanel} from './simulation-ui';
import {simulationDemo} from './simulation-demos';
import './style.css';
import './shell';
import { RequestGate, ownedRequest, type RequestToken } from './app-state';
import { startRecording, type RecordingSession } from './recording';
import { PhysicsRenderer } from './renderer';
import { analysisPayload, chooseProvider, readProviderPreference, saveProviderPreference, type ProviderId, type ProviderStatus } from './provider';
import type { PhysicsResponse } from './types';

const element = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
const problem = element<HTMLTextAreaElement>('problem');
const form = element<HTMLFormElement>('problem-form');
const canvas = element<HTMLCanvasElement>('simulation');
const timeline = element<HTMLInputElement>('timeline');
const speed = element<HTMLSelectElement>('speed');
const use3d = element<HTMLInputElement>('use-3d');
const renderer = new PhysicsRenderer(canvas);
const gate = new RequestGate();
const useInteractive=element<HTMLInputElement>('use-interactive');
let interactionActive=false, regenerateInteractive=false;
const simulationPanel=new SimulationPanel(element('simulation-panel'),element('simulation-content'),r=>{interactionActive=!!r;renderer.setSimulation(r);time=0;setPlaying(!!r);updateInteractionStatus();timeline.max=String(r&&current?.scene?Math.max(1000,60/current.scene.duration*1000):1000);},toast,()=>setPlaying(true));
renderer.onManipulationWarning=message=>toast(message);
renderer.onSupportManipulation=()=>setPlaying(true);
renderer.onSimulationError=error=>{setPlaying(false);simulationPanel.clear();toast(error.message);};
let current: PhysicsResponse | null = null;
let request: AbortController | null = null;
let activeTask = '';
let playing = false;
let time = 0;
let previous = 0;
let toastTimer = 0;
let recording: { session: RecordingSession; start: number; duration: number } | null = null;
let animation = 0, suspended = false, projectsRevision = 0;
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

function updateInteractionStatus():void {
  const message=element('interaction-status'),action=element<HTMLButtonElement>('interaction-action');
  action.hidden=!current?.scene;
  if(!current?.scene){message.textContent='';return;}
  if(!current.simulation){message.textContent='Cảnh này chưa có mô hình tương tác: chỉ phát hoạt ảnh và điều khiển camera. Muốn kéo vật hoặc đổi lực, bật yêu cầu tương tác rồi tạo lại cảnh.';action.textContent='Bật yêu cầu tương tác';}
  else if(!interactionActive){message.textContent='Có mô hình tương tác nhưng chưa khởi động. Kiểm tra giả định và bấm Bắt đầu thí nghiệm trong bảng bên dưới.';action.textContent='Mở bảng · bắt đầu thí nghiệm';}
  else {message.textContent=current.simulation.fluids?.length?'Đang bật thủy tĩnh · kéo khối xuống nước rồi thả, đổi khối lượng riêng trong bảng thí nghiệm. Bể và mặt nước đứng yên.':'Đang bật tương tác · kéo vật; Shift + kéo ngang mặt đỡ để xoay trục Z. Góc và vị trí nằm trong bảng thí nghiệm.';action.textContent='Mở bảng tham số';}
}
element('interaction-action').addEventListener('click',()=>{
  if(request||recording||!current?.scene)return;
  if(!current.simulation){regenerateInteractive=true;useInteractive.checked=true;useInteractive.scrollIntoView({block:'center'});useInteractive.focus();element('run-status').textContent='Đã bật yêu cầu tương tác. Nhấn Phân tích và dựng cảnh để tạo mô hình mới; chưa gọi AI.';}
  else {const panel=element<HTMLDetailsElement>('simulation-panel');panel.open=true;panel.scrollIntoView({block:'center'});}
});
useInteractive.addEventListener('change',()=>{regenerateInteractive=useInteractive.checked&&!current?.simulation;});
function updateControls(): void {
  const ready = Boolean(current?.scene);
  const busy = Boolean(recording || request);
  element<HTMLButtonElement>('interaction-action').disabled=busy;
  use3d.disabled=busy;useInteractive.disabled=busy;simulationPanel.setBusy(busy);
  element<HTMLButtonElement>('demo-force').disabled=busy;element<HTMLButtonElement>('demo-rope').disabled=busy;
  for (const id of ['play', 'reset', 'timeline', 'speed', 'save-image', 'record-video', 'copy-prompt', 'view-mode', 'reset-view', 'zoom-in', 'zoom-out']) {
    (element(id) as HTMLButtonElement | HTMLInputElement | HTMLSelectElement).disabled = !ready || Boolean(recording) || Boolean(request);
  }
  element<HTMLButtonElement>('export-project').disabled = !current || Boolean(request) || Boolean(recording);
  element('cancel-task').hidden = !request;
  element<HTMLButtonElement>('apply-scene').disabled = !current || Boolean(request) || Boolean(recording);
  element<HTMLButtonElement>('generate').disabled = Boolean(request) || Boolean(recording);
  element<HTMLButtonElement>('demo').disabled = Boolean(request) || Boolean(recording);
  element<HTMLInputElement>('import-project').disabled = busy;
  element<HTMLTextAreaElement>('scene-json').disabled = busy;
  for (const button of document.querySelectorAll<HTMLButtonElement>('#project-list button')) button.disabled = busy;
  renderer.setInteractionEnabled(!busy);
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
    element('provider-help').textContent = providerStatus?.pipeline?.message || 'Chưa có nguồn AI khả dụng. Bạn vẫn có thể mở cảnh mẫu.';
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
  simulationPanel.clear();
  current = null;updateInteractionStatus();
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
  element<HTMLTextAreaElement>('scene-json').value = '';
  element('edit-result').textContent = '';
  projectLocation();
  updateControls();
}

function projectLocation(id?: string): void {
  const url = new URL(location.href);
  if (id) url.searchParams.set('project', id); else url.searchParams.delete('project');
  history.replaceState(null, '', url);
}

function sceneLabels(): void {
  updateInteractionStatus();
  const mode = element<HTMLSelectElement>('view-mode').value === '3d' ? '3d' : '2d';
  const real3d=current?.scene?.dimension==='3d';
  element<HTMLSelectElement>('view-mode').querySelector<HTMLOptionElement>('option[value="3d"]')!.textContent=real3d?'3D · Blender MCP':'3D · khối nổi (từ 2D)';
  const label = real3d?'3D · BLENDER MCP':mode === '3d' ? '3D · KHỐI NỔI TỪ SƠ ĐỒ' : 'HÌNH 2D';
  element('scene-source').textContent = !current?.scene ? 'PHÂN TÍCH · KHÔNG CÓ HÌNH'
    : `${label} · ${current.source === 'demo' ? 'MẪU · KHÔNG TỐN API' : current.source === 'saved' ? 'PROJECT ĐÃ LƯU' : current.providerModel || 'AI'}`;
  canvas.setAttribute('aria-label', real3d?'Mô hình không gian 3D từ Blender MCP':mode === '3d' ? 'Khối nổi ba chiều từ sơ đồ toán và vật lí' : 'Hình minh họa toán và vật lí hai chiều');
  element('scene-caption').textContent = !current?.scene ? 'Kết quả này không có hình minh họa.'
    : `${current.scene.caption || 'Hình minh họa trên mặt phẳng XY.'}${real3d?' · Model Blender '+current.blender?.version:mode === '3d' ? ' Khối nổi giữ nguyên chuyển động; không suy ra hình học không gian.' : ''}`;
}

function list(id: string, values: string[]): void {
  const target = element<HTMLUListElement>(id);
  target.replaceChildren(...(values.length ? values : ['Chưa có dữ liệu.']).map((text) => {
    const item = document.createElement('li');
    item.textContent = text;
    return item;
  }));
}

async function showResult(response: PhysicsResponse,token:RequestToken): Promise<void> {
  simulationPanel.clear();
  await renderer.load(response);
  if(!gate.owns(token)||suspended)return;
  use3d.checked=response.scene?.dimension==='3d';
  if(use3d.checked)element<HTMLSelectElement>('view-mode').value='3d';
  current = response;
  useInteractive.checked=!!response.simulation;
  if(response.simulation)regenerateInteractive=false;
  simulationPanel.show(response);
  time = 0;
  timeline.value = '0';
  if (response.source === 'saved' || response.problem !== undefined) {
    problem.value = gate.resultProblem;
    element('char-count').textContent = `${problem.value.length} / 6000`;
  }
  setPlaying(Boolean(response.scene) && !matchMedia('(prefers-reduced-motion: reduce)').matches);
  element('scene-title').textContent = response.title;
  sceneLabels();
  element('analysis-title').textContent = response.title;
  element('analysis-summary').textContent = response.summary;
  list('givens', response.analysis.givens);
  list('calculations', [...response.analysis.principles, ...response.analysis.calculations]);
  list('answers', response.analysis.answers);
  const notes = element('notes');
  notes.replaceChildren(...[...response.assumptions.map((text) => `Giả định: ${text}`), ...response.warnings.map((text) => `Lưu ý: ${text}`)].map((text) => {
    const item = document.createElement('p'); item.textContent = text; return item;
  }));
  element('run-status').textContent = response.cached ? 'Đã mở cache đã kiểm chứng · không gọi AI.' : response.source === 'saved' ? 'Đã mở project trên ổ đĩa · không gọi AI.' : response.source === 'demo' ? 'Đang dùng cảnh mẫu đã được kiểm tra.' : response.saveWarning || 'Đã kiểm tra cấu trúc, quỹ đạo và ràng buộc khai báo; đã lưu project. Nội dung khoa học cần giáo viên xem lại.';
  element<HTMLTextAreaElement>('scene-json').value = JSON.stringify(response, null, 2);
  projectLocation(response.projectId);
  void refreshProjects();
  updateControls();
}

async function fetchScene(url: string, token: RequestToken, options?: RequestInit | (() => Promise<RequestInit>), originalProblem = token.problem): Promise<boolean> {
  if (recording || suspended || !gate.owns(token)) return false;
  stopRequest();
  const controller = new AbortController();
  request = controller;
  updateControls();
  element('run-status').textContent = 'Đang dựng đặc tả cảnh…';
  const startedAt = Date.now();
  const requestId = crypto.randomUUID();
  const managed=url==='/api/analyze'||url.startsWith('/api/blender/')||url==='/api/projects';
  activeTask = managed ? requestId : '';
  let watching = true;
  let checking = false;
  const progressTimer = managed ? window.setInterval(async () => {
    if (checking || !watching || !gate.owns(token) || controller.signal.aborted) return;
    checking = true;
    try {
      const response = await fetch(`/api/tasks/${requestId}`, { cache: 'no-store' });
      if (!response.ok) return;
      const progress = await response.json() as { id: string; startedAt: number; phase: string; timeoutSeconds: number };
      if (!watching || !gate.owns(token) || controller.signal.aborted || progress.id !== requestId || progress.startedAt < startedAt - 2000) return;
      const label = progress.phase === 'BLENDER' ? 'Blender đang dựng model 3D qua MCP'
        : progress.phase === 'BLENDER_START' ? 'Đang kết nối Blender 5.3'
        : progress.phase === 'ANALYZE' ? 'Bước 1/3 · Phân tích đề'
        : progress.phase === 'GENERATE' ? 'Bước 2/3 · Dựng animation'
        : progress.phase === 'REVIEW' ? 'Bước 3/3 · Kiểm tra và sửa'
        : progress.phase === 'reasoning' ? 'AI đã phản hồi, đang suy luận'
        : progress.phase === 'generating' ? 'AI đang trả nội dung cảnh'
        : progress.phase === 'queued' ? 'Đang chờ lượt AI' : progress.phase === 'starting' ? 'Đang kết nối AI' : progress.phase === 'waiting' ? 'Cline đã khởi chạy, đang chờ phản hồi từ AI' : null;
      if (label) element('run-status').textContent = `${label} · ${Math.floor((Date.now() - progress.startedAt) / 1000)} giây · giới hạn ${progress.timeoutSeconds} giây`;
    } catch { /* The analyze response remains authoritative. */ }
    finally { checking = false; }
  }, 2000) : undefined;
  try {
    const owned = await ownedRequest(gate, token, async () => {
      const prepared = typeof options === 'function' ? await options() : options;
      if (!gate.owns(token) || controller.signal.aborted) throw new DOMException('Cancelled', 'AbortError');
      const headers = new Headers(prepared?.headers);
      headers.set('x-lab-request-id', requestId);
      const response = await fetch(url, { ...prepared, headers, signal: controller.signal });
      const data = await response.json() as PhysicsResponse & { error?: string };
      return { response, data };
    });
    if (!owned) return false;
    const { response, data } = owned;
    if (!response.ok) throw new Error(data.error || 'Máy chủ không trả cảnh hợp lệ.');
    if (gate.commit(token, data, originalProblem)) { await showResult(data,token); return gate.owns(token); }
  } catch (error) {
    if (!gate.owns(token)) return false;
    if ((error as Error).name !== 'AbortError') {
      const message = (error as Error).message;
      element('run-status').textContent = message;
      toast(message);
    }
  } finally {
    watching = false;
    window.clearInterval(progressTimer);
    if (request === controller) { request = null; activeTask = ''; }
    updateControls();
  }
  return false;
}

problem.addEventListener('input', () => {
  cancelActive();
  gate.edit(problem.value);
  element('char-count').textContent = `${problem.value.length} / 6000`;
  clearScene('Đề đã thay đổi. Hãy phân tích lại để tạo cảnh mới.');
  element('run-status').textContent = 'Đề đã thay đổi; kết quả cũ đã được xóa.';
});
use3d.addEventListener('change',()=>{
  cancelActive();gate.edit(problem.value);
  element<HTMLSelectElement>('view-mode').value=use3d.checked?'3d':'2d';
  renderer.setMode(use3d.checked?'3d':'2d');
  clearScene(use3d.checked?'Chế độ Blender 3D. Tạo cảnh mới hoặc mở cảnh mẫu 3D không gọi AI.':'Chế độ 2D. Tạo cảnh mới hoặc mở cảnh mẫu.');
  element('run-status').textContent=use3d.checked?'3D đã chọn · Blender sẽ khởi động khi cần.':'Đã chọn minh họa 2D.';
});

form.addEventListener('submit', (event) => {
  event.preventDefault();
  if (request || recording || suspended) return;
  if (!selectedProvider) { toast('Chưa có nguồn AI khả dụng. Hãy kiểm tra cấu hình máy chủ.'); return; }
  gate.edit(problem.value);
  const token = gate.begin();
  if (!token) { toast('Hãy nhập đề bài từ 15 đến 6.000 ký tự.'); problem.focus(); return; }
  clearScene('Đang phân tích đề và dựng cảnh mới…');
  const provider = selectedProvider;
  if(use3d.checked&&provider!=='api'){toast('3D qua Blender hiện dùng pipeline API ba slot. Có thể mở mẫu 3D không cần AI.');return;}
  void fetchScene('/api/analyze', token, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({...analysisPayload(token.problem, provider,use3d.checked),...(useInteractive.checked?{interactive:true,...(regenerateInteractive?{force:true}:{})}:{})}) });
});

for (const input of providerInputs) {
  input.addEventListener('change', () => {
    if (!input.checked || input.disabled) return;
    selectedProvider = input.value as ProviderId;
    saveProviderPreference(localStorage, selectedProvider);
    renderProviderControls();
  });
}

element('demo').addEventListener('click', () => { if (!request && !recording) void fetchScene(use3d.checked?'/api/blender/demo':'/api/demo', gate.snapshot(), use3d.checked?{method:'POST'}:undefined, ''); });
element('play').addEventListener('click', () => setPlaying(!playing));
element('reset').addEventListener('click', () => { time = 0;simulationPanel.reset(); });
timeline.addEventListener('input', () => { if (current?.scene) time = Number(timeline.value) / 1000 * current.scene.duration; });

element('copy-prompt').addEventListener('click', async () => {
  if (!current?.prompt) return;
  try { await navigator.clipboard.writeText(current.prompt); toast('Đã sao chép prompt dựng cảnh.'); }
  catch { toast('Trình duyệt không cho phép truy cập clipboard.'); }
});

element('save-image').addEventListener('click', () => {
  if (!current?.scene || request || recording) return;
  const token = gate.snapshot();
  renderer.renderAt(time);
  canvas.toBlob((blob) => {
    if (!blob || !gate.owns(token) || suspended) return;
    download(blob, 'physics-studio.png');
    toast('Đã xuất ảnh PNG của khung hiện tại.');
  }, 'image/png');
});

element('record-video').addEventListener('click', () => {
  if (request || recording || suspended) return;
  if (!current?.scene || !canvas.captureStream || !window.MediaRecorder) { toast('Trình duyệt này chưa hỗ trợ ghi WebM.'); return; }
  const mime = ['video/webm;codecs=vp9', 'video/webm;codecs=vp8', 'video/webm'].find((type) => MediaRecorder.isTypeSupported(type));
  if (!mime) { toast('Không tìm thấy bộ mã hóa WebM phù hợp.'); return; }
  const oldTime = time, wasPlaying = playing, duration = interactionActive?Math.max(time,current.scene.duration):current.scene.duration;
  time = 0; setPlaying(false); renderer.setInteractionEnabled(false); renderer.renderAt(0);
  const session = startRecording({
    createStream: () => canvas.captureStream(60),
    createRecorder: (stream) => new MediaRecorder(stream as MediaStream, { mimeType: mime, videoBitsPerSecond: 6_000_000 }) as unknown as RecordingSession['recorder'],
    mimeType: mime,
    onRestore: () => { recording = null; time = oldTime; setPlaying(wasPlaying); renderer.setInteractionEnabled(true); updateControls(); },
    onSuccess: (blob) => { download(blob, 'physics-studio.webm'); toast('Đã xuất video WebM.'); },
    onFailure: () => toast('Ghi video thất bại.'),
  });
  if (session) { recording = { session, start: performance.now(), duration }; updateControls(); toast('Đang ghi toàn bộ chuyển động từ đầu.'); }
});

function download(blob: Blob, filename: string): void {
  const url = URL.createObjectURL(blob);
  const anchor = document.createElement('a');
  anchor.href = url; anchor.download = filename; anchor.click();
  window.setTimeout(() => URL.revokeObjectURL(url), 30_000);
}

function frame(now: number): void {
  if (suspended) return;
  const delta = previous ? Math.min((now - previous) / 1000, 0.1) : 0;
  previous = now;
  if (recording) {
    time = Math.min((now - recording.start) / 1000, recording.duration);
    if (time >= recording.duration) recording.session.stop();
  } else if (playing && current?.scene){if(interactionActive){const limit=Math.max(60,current.scene.duration);time=Math.min(time+delta*Number(speed.value),limit);if(time>=limit)setPlaying(false);}else time=(time+delta*Number(speed.value))%current.scene.duration;}
  renderer.renderAt(time);simulationPanel.update();element('zoom-level').textContent=`${renderer.zoomPercent}%`;
  if(!recording&&playing&&interactionActive){const outside=renderer.outsideObservation();if(outside.length){setPlaying(false);element('run-status').textContent=`Vật ra khỏi vùng quan sát: ${outside.join(', ')}. Đã tạm dừng; bấm ↺ để khôi phục đề gốc.`;toast('Đã tạm dừng vì vật ra khỏi vùng quan sát. Bấm ↺ để khôi phục.');}}
  if (current?.scene) timeline.value = String(time / current.scene.duration * 1000);
  element('time').textContent = `${time.toFixed(2)} s`;
  animation = requestAnimationFrame(frame);
}

const resizeObserver = new ResizeObserver(() => { if (!suspended) renderer.resize(); });
resizeObserver.observe(canvas.parentElement!);
animation = requestAnimationFrame(frame);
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
function stopRequest(): void {
  renderer.cancelPendingLoad();
  const id = activeTask;
  if (id) void fetch(`/api/tasks/${id}/cancel`, {method:'POST'}).catch(() => {});
  request?.abort(); request = null; activeTask = ''; updateControls();
}
function cancelActive(): void { gate.cancel(); stopRequest(); }
element('cancel-task').addEventListener('click', () => { cancelActive(); element('run-status').textContent = 'Đã yêu cầu hủy tác vụ.'; });
element<HTMLSelectElement>('view-mode').addEventListener('change', () => {
  if(current)simulationPanel.show(current);
  const mode = element<HTMLSelectElement>('view-mode').value === '3d' ? '3d' : '2d'; renderer.setMode(mode);
  sceneLabels();
});
element('zoom-in').addEventListener('click',()=>renderer.zoomBy(1.2));
element('zoom-out').addEventListener('click',()=>renderer.zoomBy(1/1.2));
element('reset-view').addEventListener('click', () => renderer.resetView());
element('export-project').addEventListener('click', () => {
  if (current && !request && !recording) download(new Blob([JSON.stringify({version:2,kind:'scene',response:current,problem:gate.resultProblem},null,2)],{type:'application/json'}),'physics-project.json');
});
element('apply-scene').addEventListener('click', async () => {
  if (!current || request || recording) return;
  const token = gate.snapshot(), originalProblem = gate.resultProblem;
  try {
    const response = JSON.parse(element<HTMLTextAreaElement>('scene-json').value) as PhysicsResponse;
    if (await fetchScene(response.scene?.dimension==='3d'?'/api/blender/build':'/api/projects', token, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ response, problem: originalProblem }) }, originalProblem)) {
      element('edit-result').textContent = 'Đã kiểm chứng và lưu bản mới. Không gọi AI.';
    }
  }
  catch (error) { element('edit-result').textContent = (error as Error).message; }
});
element<HTMLInputElement>('import-project').addEventListener('change', async event => {
  const input = event.target as HTMLInputElement, file = input.files?.[0];
  if (!file || request || recording) { input.value = ''; return; }
  await fetchScene('/api/projects', gate.snapshot(), async () => {
    if (file.size > 250_000) throw Error('Project tối đa 250 KB.');
    const parsed = JSON.parse(await file.text());
    if (!parsed || typeof parsed !== 'object') throw Error('Project phải là JSON object.');
    const originalProblem = parsed.problem ?? '';
    if (typeof originalProblem !== 'string' || originalProblem.length > 6000) throw Error('Đề bài trong project không hợp lệ.');
    return { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ response: parsed.response ?? parsed, problem: originalProblem }) };
  }, '');
  input.value = '';
});
async function refreshProjects(): Promise<void> {
  const version = ++projectsRevision;
  try {
    const res = await fetch('/api/projects'); if (!res.ok) return; const saved = await res.json() as Array<{id:string;title:string}>;
    if (suspended || version !== projectsRevision) return;
    element('project-list').replaceChildren(...saved.map(item => {
      const button = document.createElement('button'); button.type = 'button'; button.textContent = item.title;
      button.addEventListener('click', () => { if (!request && !recording) void fetchScene(`/api/projects/${encodeURIComponent(item.id)}`, gate.snapshot(), undefined, ''); }); return button;
    }));
    updateControls();
  } catch { /* Existing project remains usable offline. */ }
}
element('refresh-projects').addEventListener('click', () => void refreshProjects()); void refreshProjects();
const requestedProject = new URLSearchParams(location.search).get('project');
if (requestedProject && /^[A-Za-z0-9-]{1,64}$/.test(requestedProject)) {
  void fetchScene(`/api/projects/${requestedProject}`, gate.snapshot(), undefined, '');
} else if(new URLSearchParams(location.search).get('mode')==='3d'){
  use3d.checked=true;
  try{problem.value=sessionStorage.getItem('physics-blender-problem')??'';sessionStorage.removeItem('physics-blender-problem');}catch{}
  element('char-count').textContent=`${problem.value.length} / 6000`;
  use3d.dispatchEvent(new Event('change'));
} else void fetchScene('/api/demo', gate.snapshot(), undefined, '');

document.addEventListener('visibilitychange', () => {
  previous = 0;
  if (document.hidden && recording) { recording.session.cancel(); toast('Đã dừng ghi vì trang không còn hiển thị.'); }
});
window.addEventListener('pagehide', event => {
  suspended = true; cancelAnimationFrame(animation); resizeObserver.disconnect();
  cancelActive(); recording?.session.cancel();
  if (!event.persisted){simulationPanel.clear();renderer.dispose();}
});
window.addEventListener('pageshow', event => {
  if (!event.persisted) return;
  suspended = false; previous = 0; resizeObserver.observe(canvas.parentElement!); void refreshProjects();
  animation = requestAnimationFrame(frame);
});


for(const kind of ['force','rope'] as const)element(`demo-${kind}`).addEventListener('click',()=>{if(request||recording)return;const token=gate.snapshot();void fetchScene('/api/projects',token,{method:'POST',headers:{'content-type':'application/json'},body:JSON.stringify({response:simulationDemo(kind),problem:''})},'');});

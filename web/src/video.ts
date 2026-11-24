import './style.css';
import { chooseProvider, readProviderPreference, saveProviderPreference, type ProviderStatus, type ProviderId } from './provider';
const el = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
type Job = {id:string;status:string;title:string;summary:string;storyboard:string[];warnings:string[];duration:number;provider:string;model:string;error:string|null};
let job: Job | null = null, busy = false, generating = false, playing = false, time = 0, previous = 0, revision = 0;
let status: ProviderStatus | null = null;
const radios = [...document.querySelectorAll<HTMLInputElement>('input[name="provider"]')];
const frame = el<HTMLIFrameElement>('video-preview');
function message(text:string) {el('video-status').textContent=text;}
function controls() {
  el<HTMLButtonElement>('create-video').disabled=busy || !radios.some(x=>x.checked);
  el<HTMLButtonElement>('demo-video').disabled=busy;
  el<HTMLTextAreaElement>('video-problem').disabled=generating;
  for(const input of radios) input.disabled=busy || !status?.providers[input.value as ProviderId]?.available;
  el<HTMLButtonElement>('render-mp4').disabled=busy || !job || !['ready','complete','render_failed'].includes(job.status);
  for(const id of ['video-play','video-reset','video-timeline']) (el(id) as HTMLButtonElement).disabled=!job || generating;
  el('video-play').textContent=playing?'Ⅱ':'▶';
}
async function api(url:string, options?:RequestInit):Promise<Job> { const response=await fetch(url,options);const data=await response.json();if(!response.ok)throw new Error(data.error||'Máy chủ không phản hồi hợp lệ.');return data; }
const post = (url:string, body?:unknown) => api(url,{method:'POST',headers:{'content-type':'application/json'},body:body===undefined?undefined:JSON.stringify(body)});
function show(current:Job) {
  el('video-title').textContent=current.title;el('video-summary').textContent=current.summary;
  el('video-source').textContent=current.provider==='demo'?'MẪU · KHÔNG TỐN API':`${current.provider.toUpperCase()} · ${current.model}`;
  el('video-storyboard').replaceChildren(...current.storyboard.map(text=>{const li=document.createElement('li');li.textContent=text;return li;}));
  el('video-warnings').replaceChildren(...current.warnings.map(text=>{const p=document.createElement('p');p.textContent=text;return p;}));
}
async function preview(current:Job, version:number) {
  const response=await fetch(`/api/videos/${current.id}/preview`);if(!response.ok)throw new Error('Không tải được bản xem trước.');const html=await response.text();if(version!==revision)return;
  const bridge=`<script>addEventListener('message',e=>{if(e.source!==parent||e.data?.type!=='physics-time')return;const t=Number(e.data.time);if(Number.isFinite(t))window.__timelines?.main?.totalTime(t,false);});parent.postMessage({type:'physics-ready',valid:typeof window.__timelines?.main?.totalTime==='function',reason:window.__physicsError||'Không đăng ký được timeline'},'*');<\/script>`;
  const diagnostics=`<script>addEventListener('error',e=>{window.__physicsError=e.message||'Lỗi tải script';});<\/script>`;
  frame.srcdoc=html.replace('<style>',diagnostics+'<style>').replace('</body>',bridge+'</body>');frame.hidden=false;el('preview-empty').hidden=true;time=0;playing=false;
}
async function poll(version:number) {
  if(version!==revision||!job)return;
  try {
    const next=await api(`/api/videos/${job.id}`);if(version!==revision)return;job=next;
    if(['generating','queued','rendering'].includes(next.status)) {message(next.status==='generating'?'AI đang biên soạn video…':next.status==='queued'?'Đang chờ lượt render…':'Đang render MP4 bằng HyperFrames…');window.setTimeout(()=>void poll(version),1500);return;}
    if(next.status==='failed')throw new Error(next.error||'Không tạo được video.');
    if(generating) {show(next);await preview(next,version);message('Bản xem trước sẵn sàng. Phát để kiểm tra trước khi xuất MP4.');}
    if(next.status==='complete') {const download=el<HTMLAnchorElement>('download-mp4');download.href=`/api/videos/${next.id}/file`;download.hidden=false;message('MP4 sẵn sàng để tải.');}
    if(next.status==='render_failed')message(next.error||'Render thất bại. Có thể thử lại.');
  } catch(error) {message((error as Error).message);if(job)job.status='failed';} finally {if(version===revision && !['generating','queued','rendering'].includes(job?.status||'')){busy=false;generating=false;controls();}}
}
async function create(demo:boolean) {
  if(busy)return;const version=++revision;busy=true;generating=true;playing=false;job=null;frame.hidden=true;frame.srcdoc='';el('preview-empty').hidden=false;el('download-mp4').hidden=true;controls();message(demo?'Đang mở mẫu…':'AI đang biên soạn video…');
  try {job=await post(demo?'/api/videos/demo':'/api/videos',demo?undefined:{problem:el<HTMLTextAreaElement>('video-problem').value,provider:radios.find(x=>x.checked)?.value});history.replaceState(null,'',`?video=${encodeURIComponent(job.id)}`);await poll(version);}catch(error){message((error as Error).message);busy=false;generating=false;controls();}
}
el('video-form').addEventListener('submit',event=>{event.preventDefault();void create(false);});
el('demo-video').addEventListener('click',()=>void create(true));
el('render-mp4').addEventListener('click',async()=>{if(!job||busy)return;busy=true;controls();try {await post(`/api/videos/${job.id}/render`);job.status='queued';void poll(revision);}catch(error){message((error as Error).message);busy=false;controls();}});
el('video-play').addEventListener('click',()=>{if(job&&time>=job.duration)time=0;playing=!playing;controls();});
el('video-reset').addEventListener('click',()=>{time=0;playing=false;controls();});
el('video-timeline').addEventListener('input',()=>{if(job)time=Number(el<HTMLInputElement>('video-timeline').value)/1000*job.duration;});
for(const input of radios)input.addEventListener('change',()=>{try{saveProviderPreference(localStorage,input.value as ProviderId);}catch{}controls();});
function tick(now:number) {const delta=previous?Math.min((now-previous)/1000,.1):0;previous=now;if(job){if(playing){time=Math.min(job.duration,time+delta*Number(el<HTMLSelectElement>('video-speed').value));if(time===job.duration){playing=false;controls();}}frame.contentWindow?.postMessage({type:'physics-time',time},'*');el<HTMLOutputElement>('video-time').value=`${time.toFixed(1)} s`;el<HTMLInputElement>('video-timeline').value=String(time/job.duration*1000);}requestAnimationFrame(tick);}
new ResizeObserver(()=>{frame.style.transform=`scale(${el('preview-shell').clientWidth/1280})`;}).observe(el('preview-shell'));
fetch('/api/status').then(async response=>{if(!response.ok)throw new Error();const data=await response.json();if(!data.providers?.api||!data.providers?.local)throw new Error();status=data;let saved:string|null=null;try{saved=readProviderPreference(localStorage);}catch{}const selected=chooseProvider(data,saved);for(const input of radios){input.checked=input.value===selected;const info=data.providers[input.value];el(`${input.value}-model`).textContent=info.available?info.model:'Chưa cấu hình';}controls();}).catch(()=>{message('Không đọc được trạng thái AI. Bạn vẫn có thể mở mẫu.');controls();});
controls();requestAnimationFrame(tick);
window.addEventListener('message',event=>{
  if(event.source!==frame.contentWindow || event.data?.type!=='physics-ready')return;
  if(!event.data.valid){if(job)job.status='preview_failed';message(`Animation không chạy: ${String(event.data.reason||'Lỗi timeline').slice(0,240)}.`);controls();}
});
const requestedVideo=new URLSearchParams(location.search).get('video');
if(requestedVideo && /^\d+-\d+$/.test(requestedVideo)) {
  busy=true;generating=true;controls();
  api(`/api/videos/${requestedVideo}`).then(async current=>{job=current;if(['ready','queued','rendering','complete','render_failed'].includes(current.status)){show(current);await preview(current,revision);generating=false;controls();}await poll(revision);}).catch(error=>{message((error as Error).message);busy=false;generating=false;controls();});
}

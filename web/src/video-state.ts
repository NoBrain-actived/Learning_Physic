export type VideoJob = {
  id: string; status: string; title: string; summary: string; storyboard: string[];
  warnings: string[]; duration: number; provider: string; model: string;
  problem?: string; error: string | null; stage?: string | null;
};
export const validVideoId = (value: unknown): value is string => typeof value === 'string' && /^\d{1,20}-\d{1,20}$/.test(value);
export const activeVideo = (status: string): boolean => ['generating', 'queued', 'rendering'].includes(status);
export const readyVideo = (status: string): boolean => ['ready', 'complete', 'render_failed'].includes(status);
export const queuedForAi = (job: Pick<VideoJob, 'status' | 'stage'>): boolean => job.status === 'queued' && job.stage === 'AI_QUEUE';
export function readVideoJob(value: unknown): VideoJob {
  if (!value || typeof value !== 'object') throw new Error('Trạng thái video không hợp lệ.');
  const v = value as Record<string, unknown>;
  if (!validVideoId(v.id) || typeof v.status !== 'string' || !['generating', 'queued', 'rendering', 'ready', 'complete', 'render_failed', 'failed', 'cancelled'].includes(v.status) || typeof v.title !== 'string'
    || typeof v.summary !== 'string' || typeof v.provider !== 'string' || typeof v.model !== 'string'
    || typeof v.duration !== 'number' || !Number.isFinite(v.duration) || v.duration <= 0 || v.duration > 30
    || !Array.isArray(v.storyboard) || v.storyboard.length > 200 || !v.storyboard.every(x => typeof x === 'string' && x.length <= 2000)
    || !Array.isArray(v.warnings) || v.warnings.length > 200 || !v.warnings.every(x => typeof x === 'string' && x.length <= 2000)
    || (v.problem !== undefined && (typeof v.problem !== 'string' || v.problem.length > 6000))
    || !(v.error === null || typeof v.error === 'string') || (v.stage != null && typeof v.stage !== 'string')) {
    throw new Error('Trạng thái video không hợp lệ.');
  }
  return v as VideoJob;
}
export function readVideoProject(value: unknown): Record<string, unknown> {
  if (!value || typeof value !== 'object') throw new Error('Project SVG phải là JSON object.');
  const v = value as Record<string, unknown>;
  if (v.version !== 2 || v.kind !== 'svg' || !v.composition || typeof v.composition !== 'object' || Array.isArray(v.composition)
    || (v.problem !== undefined && (typeof v.problem !== 'string' || v.problem.length > 6000))) {
    throw new Error('Cần project SVG phiên bản 2.');
  }
  return v;
}
export function validSnapshot(value: unknown): value is string {
  if (typeof value !== 'string' || value.length <= 10 || value.length > 500_000
    || !/^\s*<svg[\s>]/i.test(value) || !/<\/svg>\s*$/i.test(value)) return false;
  // XML references are resolved before CSS; escapes and at-rules are unnecessary for paint snapshots.
  const decoded = value.replace(/&#(x[\da-f]+|\d+);|&(quot|apos|amp|lt|gt);/gi, (_, numeric: string | undefined, named: string | undefined) => {
    if (numeric) {
      const code = numeric[0].toLowerCase() === 'x' ? parseInt(numeric.slice(1), 16) : Number(numeric);
      return code > 0 && code <= 0x10ffff ? String.fromCodePoint(code) : '\\';
    }
    return ({ quot: '"', apos: "'", amp: '&', lt: '<', gt: '>' } as Record<string, string>)[named!.toLowerCase()];
  }).replace(/\/\*[\s\S]*?\*\//g, '');
  if (/<[!?]|\\|@|<\s*\/?\s*(?:script|foreignObject|image|use|iframe|object|embed|a|animate\w*|set)\b|\bon\w+\s*=|(?:href|src)\s*=/i.test(decoded)) return false;
  const withoutLocalUrls = decoded.replace(/\burl\(\s*(?:#[\w.:-]+|"#[\w.:-]+"|'#[\w.:-]+')\s*\)/gi, '');
  return !/\burl\s*\(/i.test(withoutLocalUrls);
}

type PreviewConnect = Pick<MessageEvent, 'source' | 'data' | 'ports'>;

export class PreviewChannel {
  private port: MessagePort | null = null;
  private disposed = false;
  constructor(readonly token: string, private receive: (value: unknown) => void) {}

  connect(event: PreviewConnect, source: MessageEventSource | null): boolean {
    if (this.disposed || this.port || !source || event.source !== source
      || event.data?.type !== 'physics-connect' || event.data.token !== this.token || event.ports.length !== 1) return false;
    const port = event.ports[0];
    this.port = port;
    port.onmessage = event => { if (!this.disposed && this.port === port) this.receive(event.data); };
    port.start();
    return true;
  }

  send(value: unknown): void { if (!this.disposed) this.port?.postMessage(value); }

  dispose(): void {
    this.disposed = true;
    if (this.port) { this.port.onmessage = null; this.port.close(); this.port = null; }
  }
}

export function previewDocument(html: string, token: string, duration: number): string {
  const bridge = `<script>(()=>{
    const channel=new MessageChannel(),port=channel.port1;
    let last=0;
    addEventListener('error',e=>{window.__physicsError=e.message||'Script failed';});
    port.onmessage=e=>{
      if(e.data?.type==='physics-time'){
        const t=Number(e.data.time);
        if(Number.isFinite(t))window.__timelines?.main?.totalTime(Math.max(0,Math.min(t,${duration})),false);
      }
      if(e.data?.type==='physics-snapshot'&&performance.now()-last>70){
        last=performance.now();
        try{
          const svg=document.querySelector('svg');if(!svg)throw Error('Missing SVG');
          const clone=svg.cloneNode(true);
          clone.setAttribute('xmlns','http://www.w3.org/2000/svg');clone.setAttribute('width','1280');clone.setAttribute('height','720');
          const style=document.createElementNS('http://www.w3.org/2000/svg','style');
          style.textContent=[...document.querySelectorAll('style')].map(s=>s.textContent).join('\\n');clone.insertBefore(style,clone.firstChild);
          const text=new XMLSerializer().serializeToString(clone);
          if(text.length>500000)throw Error('Snapshot too large');
          port.postMessage({type:'physics-snapshot',svg:text});
        }catch{port.postMessage({type:'physics-snapshot-error'});}
      }
    };
    port.start();
    parent.postMessage({type:'physics-connect',token:${JSON.stringify(token)}},'*',[channel.port2]);
    addEventListener('DOMContentLoaded',()=>port.postMessage({type:'physics-ready',valid:typeof window.__timelines?.main?.totalTime==='function',reason:window.__physicsError||'Timeline unavailable'}),{once:true});
  })();<\/script>`;
  // Install before generated scripts so the private port never enters their message handlers.
  return html.replace(/<\/head>/i, `${bridge}</head>`);
}

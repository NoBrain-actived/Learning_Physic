import { describe, expect, it } from 'vitest';
import { activeVideo, PreviewChannel, queuedForAi, readyVideo, readVideoJob, readVideoProject, validSnapshot, validVideoId } from './video-state';
const job = { id: '1795692340000-4', status: 'ready', title: 'Vật rơi', summary: 'Mô hình', storyboard: [], warnings: [], duration: 12, provider: 'saved', model: 'JSON', error: null };
describe('saved SVG project contracts', () => {
  it('rejects path traversal and malformed job IDs', () => {
    expect(validVideoId(job.id)).toBe(true);
    for (const id of ['../../x', 'render-123', '1-2/3', '', null, '1-2?x']) expect(validVideoId(id)).toBe(false);
  });
  it('distinguishes active work from reusable projects', () => {
    for (const s of ['generating', 'queued', 'rendering']) expect(activeVideo(s)).toBe(true);
    for (const s of ['ready', 'complete', 'render_failed']) { expect(readyVideo(s)).toBe(true); expect(activeVideo(s)).toBe(false); }
    expect(readyVideo('cancelled')).toBe(false);
  });
  it('distinguishes a queued AI generation from a queued MP4 render', () => {
    expect(queuedForAi({ status: 'queued', stage: 'AI_QUEUE' })).toBe(true);
    expect(queuedForAi({ status: 'queued', stage: null })).toBe(false);
  });
  it('validates incoming status instead of trusting JSON casts', () => {
    expect(readVideoJob(job)).toEqual(job);
    for (const value of [{ ...job, duration: 0 }, { ...job, duration: Infinity }, { ...job, id: '../bad' }, { ...job, warnings: [5] }, null]) expect(() => readVideoJob(value)).toThrow();
  });
  it('requires versioned SVG project envelopes', () => {
    expect(readVideoProject({ version: 2, kind: 'svg', composition: {} }).kind).toBe('svg');
    for (const value of [{ version: 1, kind: 'svg', composition: {} }, { version: 2, kind: 'scene', response: {} }, {}]) expect(() => readVideoProject(value)).toThrow();
  });
  it('accepts only bounded self-contained SVG snapshots', () => {
    expect(validSnapshot('<svg xmlns="http://www.w3.org/2000/svg"><rect width="5"/></svg>')).toBe(true);
    expect(validSnapshot('<svg><path fill="url(#gradient)"/></svg>')).toBe(true);
    for (const value of ['<svg><script>alert(1)</script></svg>', '<svg onload="x()"></svg>', '<svg><image href="https://bad"/></svg>', '<svg><style>@import "x"</style></svg>', '<svg><style>path{fill:url(https://bad)}</style></svg>', '<svg>' + ' '.repeat(500_000) + '</svg>', null]) expect(validSnapshot(value)).toBe(false);
  });
  it('rejects encoded and escaped external snapshot resources', () => {
    for (const svg of [
      '<svg><rect fill="url(&#104;ttps://external.test/a)"/></svg>',
      '<svg><rect fill="url&#40;https://external.test/a&#41;"/></svg>',
      '<svg><style>rect{fill:u\\72l(https://external.test/a)}</style></svg>',
      '<svg><style>@im\\70ort "https://external.test/a";</style></svg>',
      '<svg><style>rect{fill:URL(//external.test/a)}</style></svg>',
      '<svg><style>rect{fill:url(#gradient) url(https://external.test/a)}</style></svg>',
      '<svg><style>rect{fill:url(#gradient}</style></svg>',
      '<svg><a href="https://external.test/a">link</a></svg>',
      '<svg><animate attributeName="href" to="https://external.test/a"/></svg>',
      '<svg><style>@font-face{src:"https://external.test/font"}</style></svg>',
      '<svg><rect style="fill:url(&quot;https://external.test/a&quot;)"/></svg>',
    ]) expect(validSnapshot(svg), svg).toBe(false);
    expect(validSnapshot('<svg><defs><linearGradient id="g"/></defs><rect fill="url(&quot;#g&quot;)"/><text>A &amp; B</text></svg>')).toBe(true);
  });
  it('rejects unknown job states and malformed optional problem fields', () => {
    for (const value of [{ ...job, status: 'surprise' }, { ...job, problem: {} }, { ...job, error: {} }, { ...job, stage: [] }]) {
      expect(() => readVideoJob(value)).toThrow();
    }
  });
  it('bounds storyboard and warning metadata before touching the DOM', () => {
    expect(() => readVideoJob({ ...job, storyboard: Array(201).fill('step') })).toThrow();
    expect(() => readVideoJob({ ...job, warnings: Array(201).fill('warning') })).toThrow();
    expect(() => readVideoJob({ ...job, storyboard: ['x'.repeat(2001)] })).toThrow();
  });
});

function portFixture() {
  const sent: unknown[] = [];
  let closed = false;
  const port = { onmessage: null as ((event: { data: unknown }) => void) | null, start() {},
    postMessage: (value: unknown) => sent.push(value), close: () => { closed = true; } };
  return { port, sent, closed: () => closed };
}

describe('sandbox preview channel ownership', () => {
  it('ignores ordinary window messages and ports from the wrong document', () => {
    const source = {} as Window, other = {} as Window, values: unknown[] = [];
    const channel = new PreviewChannel('current-preview', value => values.push(value));
    const { port } = portFixture();
    expect(channel.connect({ source, data: { type: 'physics-ready', valid: true }, ports: [] }, source)).toBe(false);
    expect(channel.connect({ source: other, data: { type: 'physics-connect', token: 'current-preview' }, ports: [port as unknown as MessagePort] }, source)).toBe(false);
    expect(channel.connect({ source, data: { type: 'physics-connect', token: 'old-preview' }, ports: [port as unknown as MessagePort] }, source)).toBe(false);
    expect(values).toEqual([]);
  });

  it('only receives and sends through the first current port, then rejects late data after disposal', () => {
    const source = {} as Window, values: unknown[] = [];
    const channel = new PreviewChannel('current-preview', value => values.push(value));
    const first = portFixture(), duplicate = portFixture();
    expect(channel.connect({ source, data: { type: 'physics-connect', token: 'current-preview' }, ports: [first.port as unknown as MessagePort] }, source)).toBe(true);
    const late = first.port.onmessage!;
    first.port.onmessage?.({ data: { type: 'physics-ready', valid: true } });
    channel.send({ type: 'physics-time', time: 2 });
    expect(values).toEqual([{ type: 'physics-ready', valid: true }]);
    expect(first.sent).toEqual([{ type: 'physics-time', time: 2 }]);
    expect(channel.connect({ source, data: { type: 'physics-connect', token: 'current-preview' }, ports: [duplicate.port as unknown as MessagePort] }, source)).toBe(false);
    channel.dispose();
    late({ data: { type: 'physics-ready', valid: false } });
    channel.send({ type: 'physics-time', time: 3 });
    expect(first.closed()).toBe(true);
    expect(values).toHaveLength(1);
    expect(first.sent).toHaveLength(1);
  });
});

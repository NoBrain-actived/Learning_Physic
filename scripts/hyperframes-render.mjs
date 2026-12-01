import { spawn } from 'node:child_process';
import { resolve, dirname, basename } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { appendFileSync, renameSync, realpathSync, lstatSync, readFileSync, writeFileSync, mkdtempSync, mkdirSync, copyFileSync, rmSync, openSync, readSync, closeSync, statSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { buildHtml } from './video-validate.mjs';
const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const dir = resolve(process.argv[2] || '');
const savedRoot = realpathSync(resolve(root, 'video-jobs'));
if (!/^\d+-\d+$/.test(basename(dir)) || lstatSync(dir).isSymbolicLink() || dirname(realpathSync(dir)) !== savedRoot) throw new Error('Invalid project directory');
const cli = resolve(root, 'render/node_modules/hyperframes/bin/hyperframes.mjs');
const env = {};
// Allowlist OS/tool lookup variables instead of guessing credential prefixes.
for (const key of Object.keys(process.env)) if (/^(?:PATH|PATHEXT|SYSTEMROOT|WINDIR|COMSPEC|TEMP|TMP|HOME|USERPROFILE|HOMEDRIVE|HOMEPATH|LOCALAPPDATA|APPDATA|LANG|LC_ALL)$/i.test(key)) env[key] = process.env[key];
Object.assign(env, {
  HYPERFRAMES_NO_TELEMETRY: '1', DO_NOT_TRACK: '1',
  HYPERFRAMES_CHROME_SANDBOX: '1', PRODUCER_RESTRICT_PAGE_NETWORK: '1',
  NODE_OPTIONS: `--import=${pathToFileURL(resolve(root, 'scripts/video-render-guard.mjs')).href}`,
});
// Explicit browser paths are configuration, not provider credentials.
for (const key of ['HYPERFRAMES_BROWSER_PATH', 'PRODUCER_HEADLESS_SHELL_PATH', 'PUPPETEER_EXECUTABLE_PATH']) if (process.env[key]) env[key] = process.env[key];
function projectText(name, limit) {
  const path = resolve(dir, name);
  const meta = lstatSync(path);
  if (!meta.isFile() || meta.size > limit) throw new Error(`Invalid or oversized ${name}`);
  return readFileSync(path, 'utf8');
}
const composition = JSON.parse(projectText('composition.json', 250_000));
const html = buildHtml(composition);
let staging;
let child;
let logBytes = 0;
const logLimit = 2 * 1024 * 1024;
const logPath=resolve(dir,'render-live.log');
try { if (!lstatSync(logPath).isFile()) throw new Error('Invalid render log'); } catch (error) { if (error.code !== 'ENOENT') throw error; }
writeFileSync(logPath, '');
staging=mkdtempSync(resolve(tmpdir(), 'physics-video-render-'));
function stop() {
  if (!child?.pid || child.exitCode !== null) return;
  if (process.platform === 'win32') spawn('taskkill.exe', ['/PID', String(child.pid), '/T', '/F'], { stdio: 'ignore', windowsHide: true });
  else { try { process.kill(-child.pid, 'SIGTERM'); } catch {} }
}
for (const signal of ['SIGINT', 'SIGTERM']) process.once(signal, () => { stop(); process.exitCode = 1; });
async function run(args) {
  child = spawn(process.execPath, [cli, ...args], { cwd: staging, env, detached: false, stdio: ['ignore','pipe','pipe'], windowsHide: true });
  for (const stream of [child.stdout, child.stderr]) stream.on('data', chunk => {
    const bounded = chunk.subarray(0, Math.max(0, logLimit - logBytes));
    logBytes += bounded.length;
    if (bounded.length) { appendFileSync(logPath, bounded); process.stdout.write(bounded); }
  });
  const code = await new Promise((resolve, reject) => { child.once('error', reject); child.once('close', resolve); });
  child = undefined;
  if (code !== 0) throw new Error(`HyperFrames ${args[0]} failed (${code})`);
}
function completeMp4(path) {
  const size = statSync(path).size;
  if (size < 24 || size > 256 * 1024 * 1024) return false;
  const fd = openSync(path, 'r');
  const boxes = new Set();
  try {
    for (let offset = 0, count = 0; offset < size;) {
      const header = Buffer.alloc(16);
      if (++count > 4096 || size - offset < 8 || readSync(fd, header, 0, 8, offset) !== 8) return false;
      let length = header.readUInt32BE(0);
      let minimum = 8;
      if (length === 1) {
        if (readSync(fd, header, 8, 8, offset + 8) !== 8) return false;
        const extended = header.readBigUInt64BE(8);
        if (extended > BigInt(Number.MAX_SAFE_INTEGER)) return false;
        length = Number(extended); minimum = 16;
      }
      if (length === 0) length = size - offset;
      if (length < minimum || length > size - offset) return false;
      const kind = header.toString('ascii', 4, 8);
      if (length > minimum && (kind !== 'ftyp' || length >= minimum + 8)) boxes.add(kind);
      offset += length;
    }
    return ['ftyp', 'moov', 'mdat'].every(kind => boxes.has(kind));
  } finally { closeSync(fd); }
}
try {
  mkdirSync(resolve(staging, 'assets'));
  writeFileSync(resolve(staging, 'index.html'), html);
  for (const name of ['gsap.min.js', 'TextPlugin.min.js']) copyFileSync(resolve(root, 'render/node_modules/gsap/dist', name), resolve(staging, 'assets', name));
  await run(['lint', staging]);
  const pending = resolve(staging, 'output.pending.mp4');
  await run(['render', staging, '--output', pending, '--fps', '30', '--quality', 'draft', '--workers', '1', '--low-memory-mode', '--no-browser-gpu', '--refuse-outside-files']);
  if (!completeMp4(pending)) throw new Error('Renderer produced an incomplete or oversized MP4');
  // Stage on the destination volume so promotion is atomic across Windows drives.
  const destinationPending=resolve(dir,'output.pending.mp4');
  const destination=resolve(dir,'output.mp4');
  for (const path of [destinationPending,destination]) {
    try { if (!lstatSync(path).isFile()) throw new Error('Invalid MP4 destination'); } catch (error) { if (error.code !== 'ENOENT') throw error; }
  }
  copyFileSync(pending, destinationPending);
  renameSync(destinationPending, destination);
} finally {
  stop();
  rmSync(staging, { recursive: true, force: true });
}

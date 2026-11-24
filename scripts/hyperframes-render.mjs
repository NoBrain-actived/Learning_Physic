import { spawn } from 'node:child_process';
import { resolve, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import { appendFileSync } from 'node:fs';
const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const dir = resolve(process.argv[2] || '');
if (!dir.startsWith(resolve(root, 'video-jobs') + (process.platform === 'win32' ? '\\' : '/'))) throw new Error('Invalid project directory');
const cli = resolve(root, 'render/node_modules/hyperframes/bin/hyperframes.mjs');
const env = { ...process.env, HYPERFRAMES_NO_TELEMETRY: '1', DO_NOT_TRACK: '1' };
// Do not forward provider credentials to the renderer process.
for (const key of Object.keys(env)) if (key.startsWith('AI_') || key.startsWith('LOCAL_AI_')) delete env[key];
async function run(args) {
  const child = spawn(process.execPath, [cli, ...args], { cwd: dir, env, stdio: ['ignore','pipe','pipe'], windowsHide: true });
  for (const stream of [child.stdout, child.stderr]) stream.on('data', chunk => { appendFileSync(resolve(dir,'render-live.log'),chunk); process.stdout.write(chunk); });
  const code = await new Promise((resolve, reject) => { child.once('error', reject); child.once('exit', resolve); });
  if (code !== 0) throw new Error(`HyperFrames ${args[0]} failed (${code})`);
}
await run(['lint', dir]);
await run(['render', dir, '--output', resolve(dir, 'output.mp4'), '--fps', '30', '--quality', 'draft', '--workers', '1', '--low-memory-mode']);

import test from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { copyFile, mkdtemp, mkdir, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { buildHtml, validateComposition } from '../scripts/video-validate.mjs';

test('checked-in compositions survive structural and AST validation', async () => {
  for (const name of ['demo.json', 'cargo-ship.json']) {
    const value = JSON.parse(await readFile(new URL(`../render/${name}`, import.meta.url), 'utf8'));
    const result = validateComposition(value);
    assert.equal(typeof result.animation, 'string');
    assert.doesNotMatch(result.animation, /(?:const|let|var)\s+tl\s*=/);
    assert.match(value.animation, /tl\.(?:fromTo|to|set)/);
  }
});

test('HTML generation resolves numeric SVG arithmetic and preserves percentage coordinates', async () => {
  const composition = JSON.parse(await readFile(new URL('../render/demo.json', import.meta.url), 'utf8'));
  composition.svg = composition.svg.replace('</svg>', '<rect id="normalized" x="100+8*14.142" width="50%"/></svg>');
  const html = buildHtml(composition);
  assert.match(html, /x="213\.136"/);
  assert.match(html, /width="50%"/);
});

test('HyperFrames lint accepts generated templates with local GSAP assets', async () => {
  const root = new URL('..', import.meta.url);
  const env = { HYPERFRAMES_NO_TELEMETRY: '1', DO_NOT_TRACK: '1' };
  for (const key of ['PATH', 'PATHEXT', 'SYSTEMROOT', 'WINDIR', 'COMSPEC', 'TEMP', 'TMP', 'HOME', 'USERPROFILE', 'HOMEDRIVE', 'HOMEPATH', 'LOCALAPPDATA', 'APPDATA', 'LANG', 'LC_ALL']) {
    if (process.env[key]) env[key] = process.env[key];
  }
  const dir = await mkdtemp(resolve(tmpdir(), 'physics-video-lint-'));
  try {
    await mkdir(resolve(dir, 'assets'));
    for (const name of ['demo.json', 'cargo-ship.json']) {
      const composition = JSON.parse(await readFile(new URL(`../render/${name}`, import.meta.url), 'utf8'));
      await writeFile(resolve(dir, 'index.html'), buildHtml(composition));
      for (const asset of ['gsap.min.js', 'TextPlugin.min.js']) {
        await copyFile(new URL(`../render/node_modules/gsap/dist/${asset}`, import.meta.url), resolve(dir, 'assets', asset));
      }
      const result = spawnSync(process.execPath, [
        fileURLToPath(new URL('../render/node_modules/hyperframes/bin/hyperframes.mjs', import.meta.url)),
        'lint', dir,
      ], { cwd: fileURLToPath(root), encoding: 'utf8', timeout: 30_000, windowsHide: true, env });
      assert.equal(result.status, 0, `${name}: ${result.stderr || result.stdout}`);
    }
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
});

test('validator removes only host timeline declaration and preserves deterministic easing', async () => {
  const base = JSON.parse(await readFile(new URL('../render/demo.json', import.meta.url), 'utf8'));
  base.animation = "const tl=gsap.timeline({paused:true});const ease=p=>(2*p+p*p)/3;tl.fromTo('#wood',{y:0},{y:156,duration:4,ease},2);";
  const { animation } = validateComposition(base);
  assert.match(animation, /const ease=p=>/);
  assert.doesNotMatch(animation, /gsap\.timeline/);
});

test('MP4 template normalizes the supported three-argument fromTo form', async () => {
  const composition = JSON.parse(await readFile(new URL('../render/demo.json', import.meta.url), 'utf8'));
  composition.animation = "tl.fromTo('#wood',{x:10,duration:1},2);";
  const html = buildHtml(composition);
  assert.match(html, /const nativeFromTo=tl\.fromTo/);
  assert.match(html, /typeof toVars==='number'\|\|typeof toVars==='string'/);
});

import test from 'node:test';
import assert from 'node:assert/strict';
import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import puppeteer from '../render/node_modules/puppeteer-core/lib/puppeteer/puppeteer-core.js';
import '../scripts/video-render-guard.mjs';
import { buildHtml } from '../scripts/video-validate.mjs';

const executablePath = process.env.VIDEO_TEST_CHROME;

test('render templates execute GSAP in sandboxed, origin-restricted Chrome', { skip: !executablePath }, async () => {
  const compositions = new Map();
  for (const name of ['demo.json', 'cargo-ship.json']) {
    compositions.set(`/${name.replace('.json', '.html')}`, buildHtml(JSON.parse(await readFile(new URL(`../render/${name}`, import.meta.url), 'utf8'))));
  }
  const shorthand = JSON.parse(await readFile(new URL('../render/demo.json', import.meta.url), 'utf8'));
  shorthand.animation = "tl.fromTo('#wood',{x:10,duration:1},2);";
  compositions.set('/from-to.html', buildHtml(shorthand));
  const assets = new Map([
    ['/assets/gsap.min.js', await readFile(new URL('../render/node_modules/gsap/dist/gsap.min.js', import.meta.url))],
    ['/assets/TextPlugin.min.js', await readFile(new URL('../render/node_modules/gsap/dist/TextPlugin.min.js', import.meta.url))],
  ]);
  const server = createServer((request, response) => {
    const path = new URL(request.url, 'http://127.0.0.1').pathname;
    const body = compositions.get(path) ?? assets.get(path);
    if (!body) { response.writeHead(404).end(); return; }
    response.writeHead(200, { 'content-type': path.endsWith('.js') ? 'text/javascript' : 'text/html' }).end(body);
  });
  await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
  let browser;
  try {
    const address = server.address();
    browser = await puppeteer.launch({
      executablePath, headless: true,
      args: [`--proxy-bypass-list=<-loopback>;127.0.0.1:${address.port}`],
      env: { HYPERFRAMES_CHROME_SANDBOX: '1' },
      timeout: 30_000,
    });
    for (const path of compositions.keys()) {
      const page = await browser.newPage();
      const errors = [];
      page.on('pageerror', error => errors.push(error.message));
      page.on('console', message => { if (message.type() === 'error') errors.push(message.text()); });
      await page.goto(`http://127.0.0.1:${address.port}${path}`, { waitUntil: 'load', timeout: 30_000 });
       const result = await page.evaluate((isShorthand) => {
         const timeline = window.__timelines.main;
         timeline.totalTime(isShorthand ? 2.5 : 0);
         return {
           duration: timeline.totalDuration(),
           elements: document.querySelectorAll('svg *').length,
           plugin: Boolean(gsap.plugins.text),
           x: isShorthand ? gsap.getProperty(document.querySelector('#wood'), 'x') : null,
         };
       }, path === '/from-to.html');
      assert.ok(result.elements > 20, `${path} did not render SVG elements`);
       assert.ok(result.plugin, `${path} did not register TextPlugin`);
       assert.ok(Math.abs(result.duration - 12) < 1e-6 || Math.abs(result.duration - 16) < 1e-6);
       if (path === '/from-to.html') assert.equal(result.x, 7.5);
      assert.deepEqual(errors, [], `${path}: ${errors.join('\n')}`);
      await page.close();
    }
  } finally {
    await browser?.close();
    await new Promise(resolve => server.close(resolve));
  }
});

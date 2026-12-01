import test from 'node:test';
import assert from 'node:assert/strict';
import { guardPage, isolatedArgs, isolatedLaunchOptions } from '../scripts/video-render-guard.mjs';

function fakePage() {
  let handler;
  const page = {
    setBypassServiceWorker: async value => assert.equal(value, true),
    setRequestInterception: async value => assert.equal(value, true),
    on: (event, callback) => { assert.equal(event, 'request'); handler = callback; },
    request(url, { navigation = false, main = false } = {}) {
      const result = { action: '', isInterceptResolutionHandled: () => false,
        isNavigationRequest: () => navigation, frame: () => main ? page.mainFrame() : {},
        continue() { this.action = 'continue'; return Promise.resolve(); },
        abort() { this.action = 'abort'; return Promise.resolve(); } };
      result.url = () => url;
      return handler(result), result;
    },
    mainFrame() { return this; },
  };
  return page;
}

test('renderer keeps Chrome sandbox and pins page server as the only direct route', () => {
  const args = isolatedArgs(['--window-size=1280,720', '--proxy-server=http://old:8', '--proxy-bypass-list=<-loopback>;127.0.0.1:3210']);
  assert.ok(args.includes('--window-size=1280,720'));
  assert.ok(args.includes('--proxy-server=http://127.0.0.1:9'));
  assert.ok(args.includes('--proxy-bypass-list=<-loopback>;127.0.0.1:3210'));
  assert.throws(() => isolatedArgs(['--no-sandbox']), /sandbox flags/);
  assert.throws(() => isolatedArgs(['--disable-web-security']), /sandbox flags/);
});

test('browser stays in the renderer process group for cancellation cleanup', () => {
  assert.equal(isolatedLaunchOptions({ detached: true }).detached, false);
});

test('render page permits only its local HyperFrames origin', async () => {
  const page = fakePage();
  await guardPage(page);
  assert.equal(page.request('about:blank', { navigation: true }).action, 'continue');
  assert.equal(page.request('http://127.0.0.1:3210/index.html', { navigation: true, main: true }).action, 'continue');
  assert.equal(page.request('http://127.0.0.1:3210/assets/gsap.min.js').action, 'continue');
  assert.equal(page.request('http://127.0.0.1:3211/api/secrets').action, 'abort');
  assert.equal(page.request('http://169.254.169.254/latest/meta-data/').action, 'abort');
  assert.equal(page.request('https://example.invalid/track').action, 'abort');
  assert.equal(page.request('not a URL').action, 'abort');
});

import puppeteer from '../render/node_modules/puppeteer-core/lib/puppeteer/puppeteer-core.js';
import { spawnSync } from 'node:child_process';

// Loaded before HyperFrames (and inherited by its workers). The dependency's
// public-network proxy still permits Internet traffic, so replace its upstream
// with a closed proxy. Only its exact page-server host:port may bypass it.
const launch = puppeteer.launch.bind(puppeteer);
const browsers = new Set();
export function isolatedArgs(args = []) {
  if (args.some(arg => /^--(?:no-sandbox|disable-setuid-sandbox|single-process|disable-web-security)(?:=|$)/.test(arg))) throw new Error('Unsafe Chrome sandbox flags refused.');
  const bypass = args.find(arg => arg.startsWith('--proxy-bypass-list='));
  const direct = bypass?.slice('--proxy-bypass-list='.length).split(';').filter(value => /^(?:localhost|127\.0\.0\.1|\[::1\]):\d+$/.test(value)) ?? [];
  return [
    ...args.filter(arg => !/^--(?:proxy-server|proxy-bypass-list)=/.test(arg)),
    '--disable-background-networking', '--disable-quic', '--no-pings',
    '--force-webrtc-ip-handling-policy=disable_non_proxied_udp',
    '--proxy-server=http://127.0.0.1:9',
    `--proxy-bypass-list=<-loopback>${direct.map(value => `;${value}`).join('')}`,
  ];
}

export function isolatedLaunchOptions(options = {}) {
  return {
    ...options,
    detached: false,
    args: isolatedArgs(options.args),
    env: { ...options.env, HYPERFRAMES_CHROME_SANDBOX: '1' },
  };
}

export async function guardPage(page) {
  let origin;
  await page.setBypassServiceWorker(true);
  await page.setRequestInterception(true);
  page.on('request', request => {
    if (request.isInterceptResolutionHandled()) return;
    let url;
    try { url = new URL(request.url()); } catch { void request.abort('blockedbyclient'); return; }
    if (request.isNavigationRequest() && url.href === 'about:blank') { void request.continue(); return; }
    if (!origin && request.isNavigationRequest() && request.frame() === page.mainFrame() && url.protocol === 'http:' && ['127.0.0.1', 'localhost', '[::1]'].includes(url.hostname) && url.port) origin = url.origin;
    if (origin && url.origin === origin && url.protocol === 'http:') void request.continue();
    else void request.abort('blockedbyclient');
  });
  return page;
}

function guardContext(context) {
  const original = context.newPage.bind(context);
  context.newPage = async (...args) => guardPage(await original(...args));
  return context;
}

puppeteer.launch = async options => {
  const browser = await launch(isolatedLaunchOptions(options));
  browsers.add(browser);
  browser.once('disconnected', () => browsers.delete(browser));
  const newPage = browser.newPage.bind(browser);
  browser.newPage = async (...args) => guardPage(await newPage(...args));
  for (const method of ['createBrowserContext', 'createIncognitoBrowserContext']) {
    if (typeof browser[method] !== 'function') continue;
    const create = browser[method].bind(browser);
    browser[method] = async (...args) => guardContext(await create(...args));
  }
  for (const page of await browser.pages()) await guardPage(page);
  return browser;
};

process.on('exit', () => {
  for (const browser of browsers) {
    const child = browser.process();
    if (!child?.pid || child.exitCode !== null) continue;
    if (process.platform === 'win32') spawnSync('taskkill.exe', ['/PID', String(child.pid), '/T', '/F'], { stdio: 'ignore', windowsHide: true, timeout: 5000 });
    else { try { process.kill(-child.pid, 'SIGKILL'); } catch { child.kill('SIGKILL'); } }
  }
});

// Edge o Chrome sin ventana, manejado por su protocolo de depuración. Sin dependencias.
import { spawn } from 'node:child_process';
import { existsSync, mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const PROGRAMAS = [
  process.env.NAVEGADOR,
  'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',
  'C:/Program Files/Google/Chrome/Application/chrome.exe',
];
export const espera = (ms) => new Promise((r) => setTimeout(r, ms));

export async function abrir(ancho, alto, escala = 1) {
  const programa = PROGRAMAS.find((p) => p && existsSync(p));
  if (!programa) throw new Error('No encontré Edge ni Chrome. Pon su ruta en la variable NAVEGADOR.');
  const perfil = mkdtempSync(join(tmpdir(), 'clipazo-fotos-'));
  const proceso = spawn(programa, ['--headless=new', '--remote-debugging-port=0', `--user-data-dir=${perfil}`, '--no-first-run', '--hide-scrollbars', '--mute-audio', '--autoplay-policy=no-user-gesture-required', 'about:blank']);
  const puerto = await new Promise((bien) => proceso.stderr.on('data', (d) => { const m = /:(\d+)\/devtools/.exec(d); if (m) bien(m[1]); }));
  const pagina = (await (await fetch(`http://127.0.0.1:${puerto}/json`)).json()).find((p) => p.type === 'page');
  const ws = new WebSocket(pagina.webSocketDebuggerUrl);
  await new Promise((r) => (ws.onopen = r));
  let n = 0;
  const pedidos = new Map();
  const oyentes = new Map();
  ws.onmessage = (e) => {
    const m = JSON.parse(e.data);
    if (m.id) pedidos.get(m.id)(m);
    else oyentes.get(m.method)?.(m.params);
  };
  const cdp = (method, params = {}) => new Promise((bien, mal) => {
    pedidos.set(++n, (m) => (pedidos.delete(m.id), m.error ? mal(new Error(m.error.message)) : bien(m.result)));
    ws.send(JSON.stringify({ id: n, method, params }));
  });
  const js = async (codigo) => {
    const r = await cdp('Runtime.evaluate', { expression: `(async () => { ${codigo} })()`, awaitPromise: true, returnByValue: true, userGesture: true });
    if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text);
    return r.result.value;
  };
  const medida = (w, h, e) => cdp('Emulation.setDeviceMetricsOverride', { width: w, height: h, deviceScaleFactor: e, mobile: false });
  await cdp('Page.enable');
  await cdp('Emulation.setFocusEmulationEnabled', { enabled: true });
  await medida(ancho, alto, escala);
  return {
    cdp, js, medida,
    al: (evento, f) => oyentes.set(evento, f),
    foto: async () => Buffer.from((await cdp('Page.captureScreenshot', { format: 'png' })).data, 'base64'),
    cerrar: async () => {
      const fin = new Promise((r) => proceso.once('exit', r));
      await cdp('Browser.close').catch(() => {});
      await fin;
      rmSync(perfil, { recursive: true, force: true, maxRetries: 5, retryDelay: 300 });
    },
  };
}

// Rehace las imágenes del README en docs/: `node herramientas/escenas.mjs && node herramientas/capturas.mjs`
// La interfaz es la de verdad con el motor simulado. Necesita ffmpeg y Edge o Chrome.
import { execFileSync, spawn } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { abrir, espera } from './navegador.mjs';

const ruta = (r) => fileURLToPath(new URL(`../${r}`, import.meta.url));
const SITIO = 'http://localhost:4792/';
const tmp = mkdtempSync(join(tmpdir(), 'clipazo-capturas-'));
const ffmpeg = (...a) => execFileSync('ffmpeg', ['-hide_banner', '-loglevel', 'error', '-y', ...a], { stdio: 'inherit' });

const servidor = spawn(process.execPath, [ruta('interfaz/node_modules/vite/bin/vite.js')], { cwd: ruta('interfaz') });
for (let i = 0; i < 100 && !(await fetch(SITIO).then((r) => r.ok, () => false)); i++) await espera(100);
const n = await abrir(1280, 800, 2);

const AYUDAS = `
  const w = (ms) => new Promise((r) => setTimeout(r, ms));
  const todos = (s) => [...document.querySelectorAll(s)].filter((e) => e.checkVisibility());
  const con = (s, t) => { const e = todos(s).find((e) => e.textContent.includes(t)); if (!e) throw Error('no está: ' + s + ' ' + t); return e; };
  const caja = () => todos('main')[0].scrollHeight > todos('main')[0].clientHeight ? todos('main')[0] : document.scrollingElement;`;
const js = (c) => n.js(AYUDAS + c);
async function ir(donde = '') {
  await n.cdp('Page.navigate', { url: SITIO + donde });
  await espera(300);
  await js(`for (let i = 0; i < 150 && !todos('.carta').length; i++) await w(50);`);
}
async function foto(nombre) {
  const png = join(tmp, 'f.png');
  writeFileSync(png, await n.foto());
  ffmpeg('-i', png, '-c:v', 'libwebp', '-quality', '86', '-compression_level', '6', ruta(`docs/${nombre}.webp`));
  console.log(nombre);
}
const ajustes = (seccion) => js(`con('nav button', 'Ajustes').click(); await w(500); con('main button', '${seccion}').click(); await w(700);`);

try {
  await ir();
  await espera(3500);
  await foto('hub');
  await js(`con('.portal', 'Sector Rojo').click(); await w(2500);`);
  await foto('galeria');
  await ir();
  await js(`con('.carta .abrir', 'Clutch').click(); await w(2500); const v = todos('video')[0]; v.muted = true; v.currentTime = 18.6; await v.play(); await w(900); v.pause(); await w(500);`);
  await foto('editor');
  await ir();
  await ajustes('Rendimiento');
  await espera(9000);
  await foto('rendimiento');
  await ajustes('Compartir');
  await js(`const m = todos('.marca-caja label, .marca-caja button, .marca-caja input')[0]; m.click(); await w(400); const i = todos('.marca-campos input')[0]; i.value = 'TuNick'; i.dispatchEvent(new Event('input', { bubbles: true })); await w(400); todos('.marca-caja')[0].scrollIntoView({ block: 'end' }); await w(500);`);
  await foto('marca');
  await ir('?claro');
  await espera(3500);
  await foto('claro');

  // El recorrido: se guardan los cuadros que pinta el navegador con la hora de cada uno.
  await n.medida(1280, 800, 1);
  await ir();
  await espera(2500);
  const cuadros = [];
  n.al('Page.screencastFrame', ({ data, metadata, sessionId }) => {
    cuadros.push([metadata.timestamp, data]);
    void n.cdp('Page.screencastFrameAck', { sessionId });
  });
  await n.cdp('Page.startScreencast', { format: 'jpeg', quality: 92 });
  await js(`
    const bajar = async (a, ms) => { const c = caja(), de = c.scrollTop, t0 = performance.now(); for (let k = 0; k < 1;) { k = Math.min(1, (performance.now() - t0) / ms); c.scrollTop = de + (a - de) * (k < .5 ? 2 * k * k : 1 - 2 * (1 - k) ** 2); await new Promise(requestAnimationFrame); } };
    await w(1500); await bajar(560, 1300); await w(500); await bajar(280, 600);
    con('.portal', 'Sector Rojo').click(); await w(1700);
    todos('.entrada-g button')[0].click(); await w(700); await bajar(0, 400);
    con('.carta .abrir', 'Clutch').click(); await w(1200);
    const v = todos('video')[0]; v.muted = true; v.currentTime = 18.5; await v.play(); await w(2000); v.pause();
    todos('.marcas button').at(-1).click(); await w(1000); con('.sentir button', 'Risa').click(); await w(1300);`);
  await n.cdp('Page.stopScreencast');
  await espera(200);
  const lista = cuadros.map(([t, d], i) => {
    writeFileSync(join(tmp, `${i}.jpg`), Buffer.from(d, 'base64'));
    return `file '${i}.jpg'\nduration ${((cuadros[i + 1]?.[0] ?? t + 0.6) - t).toFixed(4)}`;
  });
  writeFileSync(join(tmp, 'lista.txt'), lista.join('\n'));
  ffmpeg('-f', 'concat', '-i', join(tmp, 'lista.txt'), '-vf', 'fps=15,scale=960:-1:flags=lanczos', '-c:v', 'libwebp_anim', '-quality', '62', '-compression_level', '4', '-loop', '0', ruta('docs/recorrido.webp'));
  console.log('recorrido', cuadros.length);

  // El aviso, tal como lo dibuja el motor, sobre una pantalla de 1080p.
  const aviso = join(tmp, 'aviso.png');
  execFileSync('cargo', ['run', '-q', '-p', 'clipazo-motor', '--example', 'dibujar_aviso', '--', 'Sector Rojo', '2', aviso], { cwd: ruta('.'), stdio: ['ignore', 'ignore', 'inherit'] });
  ffmpeg('-ss', '3.2', '-i', ruta('interfaz/muestras/rift.mp4'), '-i', aviso, '-filter_complex', '[0]scale=1920:-1,crop=1280:720:320:0[f];[1]crop=iw:ih/5:0:ih*4/5,scale=iw/2:-1:flags=lanczos[a];[f][a]overlay=(W-w)/2:12', '-frames:v', '1', '-c:v', 'libwebp', '-quality', '86', ruta('docs/aviso.webp'));

  // La tarjeta que sale al compartir el enlace del repositorio.
  await n.medida(1280, 640, 1);
  const uri = (r, tipo) => `data:${tipo};base64,${readFileSync(ruta(r)).toString('base64')}`;
  const html = `<style>@font-face{font-family:B;src:url(${uri('motor/recursos/bai-jamjuree-700.ttf', 'font/ttf')})}body{margin:0;height:640px;overflow:hidden;background:radial-gradient(900px 620px at 88% 30%,#7a2c12,#07080c 72%);font-family:B;color:#fff}img.l{width:104px;height:104px;object-fit:cover}h1{font-size:92px;margin:22px 0 6px;line-height:1}p{font-size:33px;line-height:1.3;width:440px;margin:0;color:#ffd9c8}.t{position:absolute;left:70px;top:134px}.c{position:absolute;left:560px;top:84px;width:900px;border-radius:16px;box-shadow:0 30px 90px #000,0 0 0 1px #ff7a4566}</style><img class="c" src="${uri('docs/hub.webp', 'image/webp')}"><div class="t"><img class="l" src="${uri('interfaz/icono.svg', 'image/svg+xml')}"><h1>Clipazo</h1><p>Clips de tus juegos, sin gastar tu PC</p></div>`;
  await n.cdp('Page.navigate', { url: 'about:blank' });
  await n.js(`document.write(${JSON.stringify(html)}); document.close(); await document.fonts.ready; await Promise.all([...document.images].map((i) => i.decode()));`);
  writeFileSync(ruta('docs/social.png'), await n.foto());
} finally {
  await n.cerrar();
  servidor.kill();
  rmSync(tmp, { recursive: true, force: true });
}

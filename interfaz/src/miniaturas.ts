import { api } from './api';
import type { Clip } from './tipos';
import { deTuVoz } from './util';

const ANCHO = 960;
const ALTO = 540;
const hechas = new Map<string, string>();
const pedidas = new Map<string, Promise<string>>();
let cola: Promise<unknown> = Promise.resolve();

/** El segundo que mejor cuenta el clip: su reacción más fuerte, o la mitad. */
export const mejorMomento = (c: Clip) => deTuVoz(c).reduce((a, m) => (m.fuerza > a.fuerza ? m : a), { t: c.segundos / 2, fuerza: -1 }).t;

export const yaHecha = (c: Clip) => hechas.get(c.ruta) ?? (c.miniatura ? api.imagen(c.ruta) : undefined);

function esNegra(v: HTMLVideoElement) {
  const c = new OffscreenCanvas(16, 9).getContext('2d')!;
  c.drawImage(v, 0, 0, 16, 9);
  return c.getImageData(0, 0, 16, 9).data.every((x, i) => i % 4 === 3 || x < 12);
}

async function sacar(c: Clip): Promise<string> {
  const v = document.createElement('video');
  v.crossOrigin = 'anonymous';
  v.muted = true;
  v.preload = 'auto';
  try {
    await new Promise<void>((bien, mal) => {
      const limite = setTimeout(() => mal(new Error('el video tardó demasiado')), 8000);
      v.onseeked = () => {
        clearTimeout(limite);
        bien();
      };
      v.onerror = () => {
        clearTimeout(limite);
        mal(new Error('el video no abrió'));
      };
      v.onloadedmetadata = () => (v.currentTime = Math.min(mejorMomento(c), v.duration / 2 + c.segundos / 2, v.duration - 0.1));
      v.src = api.video(c.ruta);
    });
    // El video dice que ya está en su sitio un poco antes de tener la imagen lista.
    let negra = esNegra(v);
    for (let i = 0; negra && i < 6; i++) {
      await new Promise((r) => setTimeout(r, 120));
      negra = esNegra(v);
    }
    const lienzo = new OffscreenCanvas(ANCHO, ALTO);
    const e = Math.max(ANCHO / v.videoWidth, ALTO / v.videoHeight);
    const [w, h] = [v.videoWidth * e, v.videoHeight * e];
    lienzo.getContext('2d')!.drawImage(v, (ANCHO - w) / 2, (ALTO - h) / 2, w, h);
    const imagen = await lienzo.convertToBlob({ type: 'image/jpeg', quality: 0.84 });
    const url = URL.createObjectURL(imagen);
    hechas.set(c.ruta, url);
    // Si de verdad es negra se muestra, pero no se guarda: la próxima vez se intenta de nuevo.
    if (!negra) void imagen.arrayBuffer().then((b) => api.ponerMiniatura(c.ruta, new Uint8Array(b))).catch(() => {});
    return url;
  } finally {
    v.removeAttribute('src');
    v.load();
  }
}

/** Una por una, para no abrir muchos videos a la vez. Después se lee del disco. */
export function miniatura(c: Clip): Promise<string> {
  let p = pedidas.get(c.ruta);
  if (!p) {
    p = cola.then(() => sacar(c));
    cola = p.catch(() => pedidas.delete(c.ruta));
    pedidas.set(c.ruta, p);
  }
  return p;
}

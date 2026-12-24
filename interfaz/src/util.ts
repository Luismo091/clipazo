import type { Ajustes, Clip } from './tipos';

export const num = (n: number, d = 0) => n.toLocaleString('es-CO', { maximumFractionDigits: d });
export const reloj = (s: number) => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, '0')}`;
export const fino = (s: number) => {
  const d = Math.round(s * 10);
  return `${reloj(Math.floor(d / 10))},${d % 10}`;
};
/** Cuánto lleva algo: 4:07 o 1:02:33. */
export const duracion = (s: number) => (s < 3600 ? reloj(s) : `${Math.floor(s / 3600)}:${reloj(s % 3600).padStart(5, '0')}`);
/** El nombre de una gráfica sin lo que sobra. */
export const corto = (g: string) => g.replace(/\((TM|R)\)|NVIDIA GeForce|Laptop GPU|Graphics|^Intel\b/g, '').replace(/\s+/g, ' ').trim() || g;
export const peso = (mb: number) => (mb >= 1000 ? `${num(mb / 1000, 1)} GB` : `${num(mb, mb < 10 ? 1 : 0)} MB`);
export const tiempo = (s: number) => (s < 60 ? `${s} s` : `${s % 60 ? reloj(s) : s / 60} min`);
export const limitar = (v: number, a: number, b: number) => Math.max(a, Math.min(b, v));
/** Lo que hiciste tú: tus gritos y tus marcas. Si no hay, lo más fuerte del juego. */
export const deTuVoz = (c: Clip) => {
  const tuyos = c.momentos.filter((m) => m.tipo !== 'juego');
  return tuyos.length ? tuyos : c.momentos;
};
export const nombre = (c: Clip) => c.titulo || `Clip de ${c.juego}`;
export const hora = (ms: number) => new Date(ms).toLocaleTimeString('es-CO', { hour: 'numeric', minute: '2-digit' });

/** Cuándo pasó, en palabras cortas. */
export function hace(ms: number) {
  const min = Math.floor((Date.now() - ms) / 60_000);
  if (min < 1) return 'Ahora mismo';
  if (min < 60) return `Hace ${min} min`;
  const d = dia(ms);
  if (d === 'Hoy') return `Hace ${Math.floor(min / 60)} h`;
  return d === 'Ayer' ? `Ayer, ${hora(ms)}` : d;
}

export function dia(ms: number) {
  const inicio = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
  const hace = Math.round((inicio(new Date()) - inicio(new Date(ms))) / 86_400_000);
  if (hace <= 0) return 'Hoy';
  if (hace === 1) return 'Ayer';
  const t = new Date(ms).toLocaleDateString('es-CO', { weekday: 'long', day: 'numeric', month: 'long' });
  return t[0].toUpperCase() + t.slice(1);
}

const CALIDAD = { Ligera: 10, Alta: 20, Máxima: 35 };
export type Calidad = keyof typeof CALIDAD;
export const CALIDADES = Object.keys(CALIDAD) as Calidad[];

export function mbpsDe(c: Calidad, alto: number, fps: number) {
  // Más cuadros o más puntos se parecen entre sí, así que el peso crece menos que ellos.
  return limitar(Math.round(CALIDAD[c] * (fps / 60) ** 0.6 * (alto / 1080) ** 1.5), 2, 200);
}

/** La calidad que mejor describe los Mbps elegidos. */
export function calidadDe({ alto, fps, mbps }: Ajustes['captura']): Calidad {
  const lejos = (c: Calidad) => Math.abs(mbpsDe(c, alto, fps) - mbps);
  return CALIDADES.reduce((a, b) => (lejos(b) < lejos(a) ? b : a));
}

/** Megabytes por segundo: video más tres pistas de sonido. */
export const mbPorSegundo = (mbps: number) => (mbps + 0.48) / 8;

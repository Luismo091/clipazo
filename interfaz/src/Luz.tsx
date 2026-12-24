import { sinMovimiento } from './efectos';

const ANCHO = 32;
const ALTO = 18;
let lienzo: HTMLCanvasElement | null = null;
let turno = 0;

function pintar(fuente: CanvasImageSource, fuerza: number) {
  const c = lienzo?.getContext('2d');
  if (!c) return;
  c.globalAlpha = fuerza;
  // Se desenfoca aquí, en 32 por 18 puntos, y no a pantalla completa: sale casi gratis.
  c.filter = 'blur(2px) saturate(1.5)';
  c.drawImage(fuente, -2, -2, ANCHO + 4, ALTO + 4);
}

/** Pasa el fondo a los colores de una imagen, con un fundido corto. */
export function iluminar(imagen: HTMLImageElement) {
  if (!imagen.complete || !imagen.naturalWidth) return;
  const yo = ++turno;
  if (sinMovimiento()) return pintar(imagen, 1);
  let n = 0;
  const paso = () => {
    if (yo !== turno) return;
    pintar(imagen, 0.16);
    if (++n < 24) requestAnimationFrame(paso);
  };
  requestAnimationFrame(paso);
}

/** Sigue los colores del video mientras corre. */
export function seguir(video: HTMLVideoElement) {
  const yo = ++turno;
  let visto = -1;
  let quedan = 0;
  const id = setInterval(() => {
    if (yo !== turno) return clearInterval(id);
    // En pausa el fundido termina y no se dibuja más.
    if (video.currentTime !== visto) quedan = 10;
    if (video.readyState < 2 || document.hidden || quedan <= 0) return;
    visto = video.currentTime;
    quedan--;
    pintar(video, 0.35);
  }, 120);
  return () => clearInterval(id);
}

export const Luz = () => (
  <div class="luz" aria-hidden="true">
    <canvas ref={(e) => void (lienzo = e)} width={ANCHO} height={ALTO} />
  </div>
);

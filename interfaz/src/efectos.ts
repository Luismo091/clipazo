import { options, type RefObject } from 'preact';
import { useEffect, useLayoutEffect, useRef } from 'preact/hooks';

/** El borde de botones y tarjetas se enciende donde está el cursor. */
export function prepararEfectos() {
  let sobre: HTMLElement | null = null;
  let marco: DOMRect;
  let pedido = 0;
  addEventListener(
    'pointermove',
    (e) => {
      const el = (e.target as Element).closest?.<HTMLElement>('button, .carta, .juego, .portada, .panel') ?? null;
      if (el !== sobre) {
        sobre = el;
        if (el) marco = el.getBoundingClientRect();
      }
      if (!el || pedido) return;
      const { clientX, clientY } = e;
      pedido = requestAnimationFrame(() => {
        pedido = 0;
        el.style.setProperty('--x', `${clientX - marco.left}px`);
        el.style.setProperty('--y', `${clientY - marco.top}px`);
        // El logo del juego y la portada se inclinan hacia el cursor.
        if (el.matches('.juego, .portada')) {
          el.style.setProperty('--u', `${((clientX - marco.left) / marco.width) * 2 - 1}`);
          el.style.setProperty('--v', `${((clientY - marco.top) / marco.height) * 2 - 1}`);
        }
      });
    },
    { passive: true },
  );
  addEventListener('scroll', () => (sobre = null), { passive: true, capture: true });

  // Mientras juegas, la ventana queda atrás: sus animaciones se detienen.
  const mirar = () => document.documentElement.toggleAttribute('data-quieta', !document.hasFocus());
  addEventListener('focus', mirar);
  addEventListener('blur', mirar);
  mirar();
}

export const quieta = () => document.documentElement.hasAttribute('data-quieta');

/** Aplica un cambio de estado en el acto, sin esperar al siguiente turno. */
export function alInstante(cambio: () => void) {
  const antes = options.debounceRendering;
  options.debounceRendering = (f) => f();
  try {
    cambio();
  } finally {
    options.debounceRendering = antes;
  }
}

export const sinMovimiento = () => matchMedia('(prefers-reduced-motion: reduce)').matches;

/** La tarjeta se convierte en el editor en vez de saltar de una pantalla a otra. */
export function conTransicion(cambio: () => void) {
  if (!document.startViewTransition || sinMovimiento()) return cambio();
  // Con la ventana oculta el navegador la cancela, pero el cambio igual se hace.
  document.startViewTransition(() => alInstante(cambio)).ready.catch(() => {});
}

const SALE = 'cubic-bezier(.2, .8, .2, 1)';

export const aparecer = (e: Element) => void (sinMovimiento() || e.animate([{ opacity: 0 }, { opacity: 1 }], 200));

/** Lo que acaba de llegar entra encendido y se va apagando. */
export const llegar = (e: Element) => void (sinMovimiento() || e.animate([{ transform: 'scale(.94)', opacity: 0, boxShadow: '0 0 70px 4px var(--ac)' }, {}], { duration: 500, easing: SALE }));

/** Las tarjetas que cambian de lugar se deslizan hasta el nuevo; las que llegan aparecen. */
/** Al pasar a otra galería no hay nada que deslizar: todas aparecen. */
export function useAcomodo(caja: RefObject<HTMLElement | null>, orden: string, grupo: string) {
  const sitios = useRef(new Map<string, number[]>());
  const estaba = useRef(grupo);
  const hijas = () => [...(caja.current!.children as HTMLCollectionOf<HTMLElement>)];
  const medir = () => new Map(hijas().map((e) => [e.dataset.ruta!, [e.offsetLeft, e.offsetTop]]));
  useEffect(() => {
    const o = new ResizeObserver(() => caja.current && (sitios.current = medir()));
    o.observe(caja.current!);
    return () => o.disconnect();
  }, []);
  useLayoutEffect(() => {
    const otra = estaba.current !== grupo;
    estaba.current = grupo;
    const antes = sitios.current;
    // Escondida detrás de otra vista no hay lugares que comparar.
    const ahora = (sitios.current = caja.current!.offsetWidth ? medir() : new Map<string, number[]>());
    if (!antes.size || !ahora.size || sinMovimiento()) return;
    // Solo las que se ven: con cientos de clips, mover el resto sería trabajo perdido.
    const m = caja.current!.closest('main')!;
    const [arriba, abajo] = [m.scrollTop - 300, m.scrollTop + m.clientHeight + 300];
    let n = 0;
    for (const e of hijas()) {
      const [x, y] = ahora.get(e.dataset.ruta!)!;
      if (y > abajo || y + e.offsetHeight < arriba) continue;
      const a = otra ? undefined : antes.get(e.dataset.ruta!);
      if (!a && e.classList.contains('nueva')) {
        llegar(e);
        continue;
      }
      const lejos = a && Math.abs(a[1] - y) > m.clientHeight;
      if (a && !lejos) {
        if (a[0] !== x || a[1] !== y) e.animate([{ transform: `translate(${a[0] - x}px, ${a[1] - y}px)` }, { transform: 'none' }], { duration: 280, easing: SALE });
      } else {
        e.animate([{ opacity: 0, transform: 'scale(.96)' }, { opacity: 1, transform: 'none' }], { duration: 220, delay: Math.min(n++, 8) * 18, easing: SALE, fill: 'backwards' });
      }
    }
  }, [orden, grupo]);
}

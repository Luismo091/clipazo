import { options } from 'preact';

/** El borde de botones y tarjetas se enciende donde está el cursor. */
export function prepararEfectos() {
  let sobre: HTMLElement | null = null;
  let marco: DOMRect;
  let pedido = 0;
  addEventListener(
    'pointermove',
    (e) => {
      const el = (e.target as Element).closest?.<HTMLElement>('button, .carta, .panel') ?? null;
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

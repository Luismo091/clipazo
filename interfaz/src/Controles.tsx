import type { InputHTMLAttributes } from 'preact';
import { useLayoutEffect, useRef } from 'preact/hooks';

type Props = Omit<InputHTMLAttributes<HTMLInputElement>, 'role' | 'type' | 'list'> & { min: number; max: number; value: number };

/** Deslizador con la parte recorrida encendida. */
export const Rango = (p: Props) => <input {...p} type="range" style={{ '--p': `${((p.value - p.min) / (p.max - p.min)) * 100}%` }} />;

/** Opciones en una sola pieza. La ficha encendida se desliza hasta la elegida. */
export function Segmento<T extends string | number>({ titulo, valor, valores, poner }: { titulo: string; valor: T; valores: [T, string][]; poner: (v: T) => void }) {
  const i = valores.findIndex(([v]) => v === valor);
  return (
    <div class="segmento" role="group" aria-label={titulo} style={{ '--n': valores.length, '--i': Math.max(0, i) }}>
      <i class={i < 0 ? 'nada' : ''} />
      {valores.map(([v, t]) => <button key={v} aria-pressed={v === valor} onClick={() => poner(v)}>{t}</button>)}
    </div>
  );
}

/** La luz de la sección abierta: una sola pieza que se desliza de un botón a otro. */
export function Guia({ de }: { de: unknown }) {
  const guia = useRef<HTMLElement>(null);
  useLayoutEffect(() => {
    const g = guia.current!;
    const poner = () => {
      const b = g.parentElement!.querySelector<HTMLElement>('[aria-pressed="true"]');
      if (b) g.style.transform = `translate(${b.offsetLeft}px, ${b.offsetTop}px) scaleX(${b.offsetWidth / 100})`;
    };
    // Al cambiar el ancho de la ventana o al llegar la letra, los botones se mueven.
    const o = new ResizeObserver(poner);
    o.observe(g.parentElement!);
    poner();
    return () => o.disconnect();
  }, [de]);
  return <i class="guia" ref={guia} />;
}

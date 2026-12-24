import type { InputHTMLAttributes } from 'preact';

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

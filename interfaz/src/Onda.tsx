import { useMemo } from 'preact/hooks';
import type { Clip } from './tipos';

/** Una figura rellena por fuente: el juego atrás y tu voz adelante. */
function figura(texto: string) {
  const alto = [...texto].map((c) => parseInt(c, 36) / 35);
  const arriba = alto.map((a, i) => `${i ? 'L' : 'M'}${i} ${(50 - a * 48).toFixed(1)}`).join('');
  const abajo = alto.map((a, i) => `L${i} ${(50 + a * 48).toFixed(1)}`).reverse().join('');
  return `${arriba}${abajo}Z`;
}

export function Onda({ de }: { de: NonNullable<Clip['onda']> }) {
  const [juego, voz] = useMemo(() => [figura(de.juego), figura(de.voz)], [de]);
  return (
    <svg class="onda-clip" viewBox={`0 0 ${de.juego.length - 1} 100`} preserveAspectRatio="none" aria-hidden="true">
      <path class="o-juego" d={juego} />
      <path class="o-voz" d={voz} />
    </svg>
  );
}

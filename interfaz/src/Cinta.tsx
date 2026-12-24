import { useEffect, useMemo, useState } from 'preact/hooks';
import { Marca, MOMENTO, Visto } from './Iconos';
import { Segmento } from './Controles';
import type { Ajustes, Estado } from './tipos';
import { tiempo } from './util';

interface Props {
  estado?: Estado;
  ajustes: Ajustes;
  /** Sube cada vez que un clip queda guardado. */
  guardados: number;
  cambiar: (a: Ajustes) => void;
  guardar: (segundos: number) => void;
}

/** Toda la onda es una sola figura: mover el corte no vuelve a dibujar ninguna barra. */
function onda(barras: number[]) {
  return barras.map((b, i) => {
    const alto = Math.max(3, b * 92);
    return `M${i + 0.18} ${50 - alto / 2}h.64v${alto}h-.64z`;
  }).join('');
}

const VACIA = Array<number>(160).fill(0);

export function Cinta({ estado, ajustes, guardados, cambiar, guardar }: Props) {
  const { memoria, clip: largo, encendida } = ajustes.captura;
  const [recien, setRecien] = useState(false);
  const captura = (c: Partial<Ajustes['captura']>) => cambiar({ ...ajustes, captura: { ...ajustes.captura, ...c } });
  const barras = estado?.barras.length ? estado.barras : VACIA;
  const figura = useMemo(() => onda(barras), [barras]);
  const viva = encendida && !!estado?.juego;
  const corte = `${(1 - largo / memoria) * 100}%`;

  useEffect(() => {
    if (!guardados) return;
    setRecien(true);
    const r = setTimeout(() => setRecien(false), 1600);
    return () => clearTimeout(r);
  }, [guardados]);

  const aprende = viva && ajustes.automatico.activo && ajustes.automatico.voz && estado.voz !== null && estado.voz < 1;
  const pie = !encendida ? 'La grabación está apagada' : !viva ? 'Abre un juego y empieza a llenarse sola' : aprende ? `Conociendo tu voz: ${Math.round(estado.voz! * 100)} %` : '';
  return (
    <section class={`panel cinta ${viva ? 'viva' : ''}`} aria-label="La cinta" style={{ '--corte': corte }}>
      <div class="izq">
        <h2 class="rotulito">La cinta</h2>
        <div class="onda">
          <input type="range" aria-label="Segundos hacia atrás que se guardan" aria-valuetext={tiempo(largo)} min={5} max={memoria} step={5} value={largo} onInput={(e) => captura({ clip: +e.currentTarget.value })} />
          <div class="caja-onda">
            <svg viewBox={`0 0 ${barras.length} 100`} preserveAspectRatio="none" aria-hidden="true"><path d={figura} /></svg>
            <div class="tramo">
              <svg viewBox={`0 0 ${barras.length} 100`} preserveAspectRatio="none" aria-hidden="true"><path d={figura} /></svg>
              {guardados > 0 && <i key={guardados} class="barrido" />}
            </div>
          </div>
          <b />
          {viva && (
            <div class="vistas">
              {estado.momentos.filter((m) => m.hace <= memoria).map((m) => (
                <span key={m.id} class={`m-${m.tipo}`} title={MOMENTO[m.tipo][0]} style={{ left: `${(1 - m.hace / memoria) * 100}%`, '--f': m.fuerza }}>{m.tipo !== 'juego' && <Marca tipo={m.tipo} lado={22} />}</span>
              ))}
            </div>
          )}
        </div>
        <div class="pie"><span>hace {tiempo(memoria)}</span><span>{pie}</span><span class={viva ? 'vivo' : ''}>ahora</span></div>
      </div>
      <div class="der">
        {encendida ? (
          <button class={`guardar ${recien ? 'recien' : ''}`} onClick={() => guardar(largo)}>
            <span class="cara"><span>Guardar {tiempo(largo)}</span><kbd>{ajustes.atajos.guardar}</kbd></span>
            <span class="cara hecho" aria-hidden={!recien}>{recien && <Visto />}Guardado</span>
          </button>
        ) : (
          <button class="guardar" onClick={() => captura({ encendida: true })}><span class="cara">Empezar a grabar</span></button>
        )}
        <Segmento titulo="Duración del clip" valor={largo} valores={[15, 30, 60, 120].filter((n) => n <= memoria).map((n) => [n, tiempo(n)])} poner={(n) => captura({ clip: n })} />
      </div>
    </section>
  );
}

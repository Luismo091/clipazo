import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'preact/hooks';
import { decir, Marca, Visto } from './Iconos';
import { Segmento } from './Controles';
import { quieta, sinMovimiento } from './efectos';
import { Juego } from './Juego';
import type { Ajustes, Estado, Logo } from './tipos';
import { tiempo } from './util';

interface Props {
  estado?: Estado;
  ajustes: Ajustes;
  logo?: Logo;
  /** Sube cada vez que un clip queda guardado. */
  guardados: number;
  cambiar: (a: Ajustes) => void;
  guardar: (segundos: number) => void;
}

/** Barras que se ven. El motor manda unas pocas más, que entran y salen por los lados. */
const VISIBLES = 160;
const TOTAL = 170;
/** La onda va un poco atrás del presente: así siempre hay sonido nuevo que mostrar. */
const ATRASO = 1.25;
/** Si el motor tarda en contestar, la cinta sigue corriendo este rato. */
const AGUANTE = 6;
const VACIA = Array<number>(TOTAL).fill(0);

/** Toda la onda es una sola figura: moverla no vuelve a dibujar ninguna barra. */
const onda = (barras: number[]) =>
  barras.map((b, i) => {
    const alto = Math.max(3, b * 92);
    return `M${i + 0.18} ${50 - alto / 2}h.64v${alto}h-.64z`;
  }).join('');

/** Desliza una capa hacia la izquierda sin que el programa tenga que dibujar cada cuadro. */
function correr(capa: Element | null, desde: number, porSegundo: number, viva: boolean) {
  if (!capa) return;
  const en = (s: number) => ({ transform: `translateX(${desde - porSegundo * s}%)` });
  const antes = capa.getAnimations();
  const anda = viva && !quieta() && !sinMovimiento();
  capa.animate([en(0), en(anda ? AGUANTE : 0)], { duration: AGUANTE * 1000, fill: 'forwards' });
  antes.forEach((a) => a.cancel());
}

export function Cinta({ estado, ajustes, logo, guardados, cambiar, guardar }: Props) {
  const { memoria, clip: largo, encendida } = ajustes.captura;
  const [recien, setRecien] = useState(false);
  const fondo = useRef<SVGSVGElement>(null);
  const encima = useRef<SVGSVGElement>(null);
  const marcas = useRef<HTMLDivElement>(null);
  const captura = (c: Partial<Ajustes['captura']>) => cambiar({ ...ajustes, captura: { ...ajustes.captura, ...c } });
  const viva = encendida && !!estado?.juego;
  const barras = viva && estado.barras.length === TOTAL ? estado.barras : VACIA;
  const figura = useMemo(() => onda(barras), [barras]);

  useLayoutEffect(() => {
    const paso = memoria / VISIBLES;
    const lugar = VISIBLES - TOTAL + 1 - (estado?.fase ?? 0) + (viva ? ATRASO / paso + 1 : 0);
    for (const c of [fondo.current, encima.current]) correr(c, (lugar / TOTAL) * 100, 100 / TOTAL / paso, viva);
    correr(marcas.current, 0, 100 / memoria, viva);
  }, [estado, memoria, viva]);

  useEffect(() => {
    if (!guardados) return;
    setRecien(true);
    const r = setTimeout(() => setRecien(false), 1600);
    return () => clearTimeout(r);
  }, [guardados]);

  const aprende = viva && ajustes.automatico.activo && ajustes.automatico.voz && estado.voz !== null && estado.voz < 1;
  const dibujo = (ref: typeof fondo) => <svg ref={ref} class="capa" viewBox={`0 0 ${TOTAL} 100`} preserveAspectRatio="none" aria-hidden="true"><path d={figura} /></svg>;
  return (
    <section class={`panel cinta ${viva ? 'viva' : ''}`} aria-label="La cinta" style={{ '--corte': `${(1 - largo / memoria) * 100}%`, '--jc': viva ? logo?.color : undefined }}>
      <Juego estado={estado} encendida={encendida} logo={logo} guardados={guardados} />
      <div class="izq">
        <h2 class="rotulito">La cinta</h2>
        <div class="onda">
          <input type="range" aria-label="Segundos hacia atrás que se guardan" aria-valuetext={tiempo(largo)} min={5} max={memoria} step={5} value={largo} onInput={(e) => captura({ clip: +e.currentTarget.value })} />
          <div class="caja-onda">
            {dibujo(fondo)}
            <div class="tramo">
              <div class="contra">{dibujo(encima)}</div>
              {guardados > 0 && <i key={guardados} class="barrido" />}
            </div>
          </div>
          <b />
          <div class="vistas" ref={marcas}>
            {viva && estado.momentos.filter((m) => m.hace <= memoria).map((m) => (
              <span key={m.id} class={`m-${m.tipo} e-${m.emocion ?? m.tipo}`} title={decir(m)} style={{ left: `${(1 - m.hace / memoria) * 100}%`, '--f': m.fuerza }}>{m.tipo !== 'juego' && <Marca tipo={m.tipo} emocion={m.emocion} lado={24} />}</span>
            ))}
          </div>
        </div>
        <div class="pie"><span>hace {tiempo(memoria)}</span>{aprende && <span>Conociendo tu voz: {Math.round(estado.voz! * 100)} %</span>}<span class={viva ? 'vivo' : ''}>ahora</span></div>
      </div>
      <div class="der">
        {encendida ? (
          <button class={`guardar marco ${recien ? 'recien' : ''}`} onClick={() => guardar(largo)}>
            <i class="gira" />
            <i class="fondo" />
            <span class="cara"><span>Guardar {tiempo(largo)}</span><kbd>{ajustes.atajos.guardar}</kbd></span>
            <span class="cara hecho" aria-hidden={!recien}>{recien && <Visto />}Guardado</span>
          </button>
        ) : (
          <button class="guardar marco" onClick={() => captura({ encendida: true })}><i class="gira" /><i class="fondo" /><span class="cara">Empezar a grabar</span></button>
        )}
        <Segmento titulo="Duración del clip" valor={largo} valores={[15, 30, 60, 120].filter((n) => n <= memoria).map((n) => [n, tiempo(n)])} poner={(n) => captura({ clip: n })} />
      </div>
    </section>
  );
}

import type { ComponentChildren } from 'preact';
import { useEffect, useState } from 'preact/hooks';
import { api } from './api';
import type { Consumo, Estado, Medicion, Parte, Paso } from './tipos';
import { corto, hace, limitar, num, peso } from './util';

/** Lo que cubre la gráfica, en segundos. */
const LARGO = 120;
type Punto = { t: number; c: Consumo };

// Fuera del componente: cambiar de sección no borra lo dibujado ni olvida una prueba en marcha.
let puntos: Punto[] = [];
let lista: Medicion[] = [];
let prueba: { paso?: Paso; error?: string } = {};

const cpuDe = (c: Consumo) => c.motor.cpu + c.ventana.cpu + c.edits.cpu;
const ramDe = (c: Consumo) => c.motor.ram_mb + c.ventana.ram_mb + c.edits.ram_mb;
const pct = (v: number) => (v > 0 && v < 0.1 ? 'menos de 0,1 %' : `${num(v, v < 10 ? 1 : 0)} %`);

/** El primer número redondo en el que cabe todo. */
function techo(v: number, minimo: number) {
  const base = 10 ** Math.floor(Math.log10(Math.max(v, minimo)));
  return [1, 1.5, 2, 3, 4, 6, 8, 10].map((n) => n * base).find((n) => n >= Math.max(v, minimo))!;
}

/** Dos franjas en un solo dibujo. Abajo la grabación y encima la ventana: el borde de arriba es el total. */
function Grafica({ ahora, mira, mirar, topes }: { ahora: number; mira?: Punto; mirar: (p?: Punto) => void; topes: [number, number] }) {
  const x = (t: number) => LARGO - (ahora - t) / 1000;
  const franja = (de: (c: Consumo) => number, tope: number, base: number) => {
    const y = (c: Consumo) => (base - limitar(de(c) / tope, 0, 1) * 44).toFixed(2);
    // Mientras no se miraba no hay datos: ahí la figura se corta.
    const trozos: Punto[][] = [];
    puntos.forEach((p, i) => (i && p.t - puntos[i - 1].t < 3500 ? trozos.at(-1)!.push(p) : trozos.push([p])));
    return trozos.map((v) => `M${x(v[0].t).toFixed(2)} ${base}${v.map((p) => `L${x(p.t).toFixed(2)} ${y(p.c)}`).join('')}V${base}Z`).join('');
  };
  const buscar = (e: PointerEvent & { currentTarget: SVGSVGElement }) => {
    const r = e.currentTarget.getBoundingClientRect();
    const t = ahora - (1 - (e.clientX - r.left) / r.width) * LARGO * 1000;
    const p = puntos.reduce<Punto | undefined>((a, b) => (!a || Math.abs(b.t - t) < Math.abs(a.t - t) ? b : a), undefined);
    mirar(p && Math.abs(p.t - t) < 4000 ? p : undefined);
  };
  return (
    <svg viewBox={`0 0 ${LARGO} 100`} preserveAspectRatio="none" role="img" aria-label="Procesador y memoria en los últimos dos minutos" onPointerMove={buscar} onPointerLeave={() => mirar(undefined)}>
      <path class="reja" d={`M0 46H${LARGO}M0 100H${LARGO}`} />
      <path class="g-ventana" d={franja(cpuDe, topes[0], 46) + franja(ramDe, topes[1], 100)} />
      <path class="g-motor" d={franja((c) => c.motor.cpu, topes[0], 46) + franja((c) => c.motor.ram_mb, topes[1], 100)} />
      {mira && <path class="mira" d={`M${x(mira.t)} 0V100`} />}
    </svg>
  );
}

const Fila = ({ clase, titulo, nota, parte }: { clase: string; titulo: string; nota: string; parte: Parte }) => (
  <li><i class={clase} /><span class="crece"><strong>{titulo}</strong><span class="sua">{nota}</span></span><span class="dato"><b>{pct(parte.cpu)}</b><span class="sua">{peso(parte.ram_mb)}</span></span></li>
);

/** Cuánto cambió, en palabras. Por debajo de `ruido` es la misma cifra. */
function Cambio({ v, antes, ruido }: { v: number; antes?: number; ruido: number }) {
  if (antes === undefined) return null;
  const d = v - antes;
  if (Math.abs(d) <= Math.max(ruido, antes * 0.1)) return <span class="sua">Igual</span>;
  const cuanto = antes > 0 ? `${num((Math.abs(d) / antes) * 100)} %` : num(Math.abs(d), 1);
  return <span class="cambio">{d < 0 ? `▼ ${cuanto} menos` : `▲ ${cuanto} más`}</span>;
}

function Resultado({ m, antes }: { m: Medicion; antes?: Medicion }) {
  const otra = (fps: number) => antes?.grabando.find((g) => g.fps === fps);
  const fila = (que: string, v: number, viejo: number | undefined, ruido: number, texto: (n: number) => string) => (
    <tr key={que}><th scope="row">{que}</th><td>{texto(v)}</td>{antes && <td class="sua">{viejo === undefined ? 'Sin dato' : texto(viejo)}</td>}{antes && <td><Cambio v={v} antes={viejo} ruido={ruido} /></td>}</tr>
  );
  const grupo = (titulo: string, filas: ComponentChildren) => <tbody><tr><th colSpan={4} scope="rowgroup">{titulo}</th></tr>{filas}</tbody>;
  const avisos = [
    m.ajeno > 25 && `Otros programas usaban ${num(m.ajeno)} % del procesador: ciérralos y mide otra vez para una cifra más firme.`,
    !m.equipo.enchufado && 'Mediste con la batería: enchufado puede dar distinto.',
    antes && antes.version !== m.version && `La anterior es de Clipazo ${antes.version}; esta, de la ${m.version}.`,
    antes && antes.grabando[0]?.codificador !== m.grabando[0]?.codificador && `La anterior la comprimió ${corto(antes.grabando[0]?.codificador ?? '')}; esta, ${corto(m.grabando[0]?.codificador ?? '')}.`,
  ].filter(Boolean);
  return (
    <div class="col">
      <div>
        <h2>Tu última medición</h2>
        <span class="sua">{hace(m.fecha)}{antes && ` · La anterior: ${hace(antes.fecha)}`}</span>
      </div>
      <table class="mediciones">
        <thead><tr><td /><th scope="col">Esta vez</th>{antes && <th scope="col">La anterior</th>}{antes && <th scope="col">Cambio</th>}</tr></thead>
        {grupo('Esperando un juego', [fila('Procesador', m.reposo.cpu, antes?.reposo.cpu, 0.05, pct), fila('Memoria', m.reposo.ram_mb, antes?.reposo.ram_mb, 5, peso)])}
        {m.grabando.map((g) => grupo(`Grabando a ${g.fps} cuadros por segundo`, [
          fila('Procesador', g.motor.cpu, otra(g.fps)?.motor.cpu, 0.1, pct),
          fila('Memoria, sin la cinta', g.motor.ram_mb - g.cinta_mb, otra(g.fps) && otra(g.fps)!.motor.ram_mb - otra(g.fps)!.cinta_mb, 8, peso),
          fila('Memoria de la gráfica', g.motor.grafica.memoria_mb, otra(g.fps)?.motor.grafica.memoria_mb, 8, peso),
          fila('Cuadros perdidos', g.perdidos, otra(g.fps)?.perdidos, 1, (n) => (n ? `${num(n)} de ${num(g.cuadros)}` : 'Ninguno')),
        ]))}
        {grupo('Al presionar tu atajo', fila('Guardar 30 segundos', m.guardar_ms, antes?.guardar_ms, 15, (n) => `${num(n)} ms`))}
      </table>
      {avisos.map((a) => <p key={a} class="sua">{a}</p>)}
    </div>
  );
}

/** Cuánto gasta Clipazo ahora mismo y cuánto gasta grabando. */
export function Rendimiento({ estado }: { estado?: Estado }) {
  const [, pintar] = useState(0);
  const [mira, mirar] = useState<Punto>();
  const midiendo = !!prueba.paso;
  const otraVez = () => pintar((n) => n + 1);

  useEffect(() => {
    void api.rendimientos().then((l) => { lista = l; otraVez(); }).catch(() => {});
    const ver = async () => {
      // Con el panel tapado no se consulta nada. Durante la prueba tampoco, para no ensuciarla.
      if (document.hidden || prueba.paso) return otraVez();
      const c = await api.consumo().catch(() => null);
      const t = Date.now();
      if (c) puntos = [...puntos.filter((p) => t - p.t < (LARGO + 3) * 1000), { t, c }];
      otraVez();
    };
    void ver();
    const r = setInterval(ver, 1000);
    return () => {
      clearInterval(r);
      void api.soltarConsumo().catch(() => {});
    };
  }, []);

  const medir = async () => {
    prueba = { paso: { titulo: 'Preparando', avance: 0 } };
    otraVez();
    try {
      lista = await api.medirRendimiento((paso) => {
        if (prueba.paso) prueba = { paso };
        otraVez();
      });
      prueba = {};
    } catch (e) {
      prueba = { error: String(e) };
    }
    otraVez();
  };

  const visto = mira ?? puntos.at(-1);
  const topes: [number, number] = [techo(Math.max(0, ...puntos.map((p) => cpuDe(p.c))), 1), techo(Math.max(0, ...puntos.map((p) => ramDe(p.c))), 100)];
  const g = visto?.c.motor.grafica;
  const [ultima, anterior] = [lista.at(-1), lista.at(-2)];
  return (
    <>
      <div class="panel vivo-ahora">
        <div><span class="sua">Procesador</span><div class="cifra">{visto ? pct(cpuDe(visto.c)).replace('menos de ', '< ') : '…'}</div><span class="sua tope">El dibujo llega a {num(topes[0], 1)} %</span></div>
        <div><span class="sua">Memoria</span><div class="cifra">{visto ? peso(ramDe(visto.c)) : '…'}</div><span class="sua tope">El dibujo llega a {peso(topes[1])}</span></div>
        <Grafica ahora={Date.now()} mira={mira} mirar={mirar} topes={topes} />
        <div class="pie"><span>Hace 2 min</span><span>{mira ? `Hace ${num((Date.now() - mira.t) / 1000)} s` : midiendo ? 'En pausa mientras mide' : 'Ahora'}</span></div>
      </div>

      <div class="col">
        <h2>En qué se va</h2>
        <ul class="reparto">
          {visto && (
            <>
              <Fila clase="g-motor" titulo="La grabación" nota={estado?.juego ? `Graba ${estado.juego}. De esa memoria, ${peso(estado.ram_mb)} son la cinta.` : 'Sin juego casi no hace nada: solo mira si abres uno.'} parte={visto.c.motor} />
              <Fila clase="g-ventana" titulo="Esta ventana" nota="Ciérrala y se libera todo. La grabación sigue." parte={visto.c.ventana} />
              {visto.c.edits.ram_mb > 0 && <Fila clase="g-ventana" titulo="El video que se está creando" nota="Termina solo en unos segundos." parte={visto.c.edits} />}
            </>
          )}
          {g && g.memoria_mb > 0 && (
            <li><i /><span class="crece"><strong>Tu tarjeta gráfica</strong><span class="sua">{`Ocupa ${pct(Math.max(g.dibujo, g.copia))} de la parte que dibuja tus juegos. El video lo comprime otra pieza que el juego no usa, y va al ${pct(g.video)}.`}</span></span><span class="dato"><b>{pct(Math.max(g.dibujo, g.copia))}</b><span class="sua">{peso(g.memoria_mb)}</span></span></li>
          )}
        </ul>
      </div>

      <div class="opcion">
        <div>
          <strong>Medir grabando</strong>
          <span class="sua" role="status">{prueba.paso ? `${prueba.paso.titulo}…` : prueba.error || (estado?.juego ? 'Cierra el juego primero: la prueba te quitaría cuadros.' : 'Graba medio minuto de imágenes inventadas. No mira tu pantalla ni toca tus clips.')}</span>
          {midiendo && <span class="rinde"><i style={{ '--v': prueba.paso!.avance }} /></span>}
        </div>
        <button class={`borde ${midiendo ? 'trabaja' : ''}`} disabled={midiendo || !!estado?.juego} onClick={() => void medir()}>{midiendo ? 'Midiendo…' : ultima ? 'Medir otra vez' : 'Medir ahora'}</button>
      </div>
      {ultima && <Resultado m={ultima} antes={anterior} />}
    </>
  );
}

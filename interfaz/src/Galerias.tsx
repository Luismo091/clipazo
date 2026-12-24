import { useEffect, useMemo, useRef, useState } from 'preact/hooks';
import { Foto } from './Foto';
import { EMOCION, Fijar, Icono, sentidos } from './Iconos';
import type { Clip, Emocion, Logo } from './tipos';
import { largo, num, peso, puntaje } from './util';

/** Los fijados tienen su propia galería. */
export const FIJADOS = '*';
/** También hay una por cada cosa que se sintió, si se repite. */
const PLURAL: Partial<Record<Emocion, string>> = { risa: 'Risas', grito: 'Gritos', felicidad: 'Celebraciones', sorpresa: 'Sustos', rabia: 'Rabietas' };
const SE_REPITE = 3;
/** Más juegos que estos quedan detrás de un botón. */
const A_LA_VISTA = 8;

export interface Galeria {
  id: string;
  nombre: string;
  clips: Clip[];
  segundos: number;
  bytes: number;
  /** Mezcla clips de juegos distintos. */
  varios: boolean;
}

const reunir = (id: string, nombre: string, clips: Clip[], varios = true): Galeria => ({
  varios,
  id,
  nombre,
  clips,
  segundos: clips.reduce((s, c) => s + c.segundos, 0),
  bytes: clips.reduce((s, c) => s + c.bytes, 0),
});

/** Una por juego, con el que jugaste más recientemente primero; después los fijados y las emociones. */
export function galerias(clips: Clip[]): Galeria[] {
  const grupos = new Map<string, Clip[]>();
  for (const c of clips) {
    const g = grupos.get(c.juego);
    if (g) g.push(c);
    else grupos.set(c.juego, [c]);
  }
  const fijados = clips.filter((c) => c.fijado);
  const lista = [...grupos].map(([juego, l]) => reunir(juego, juego, l, false));
  if (fijados.length) lista.push(reunir(FIJADOS, 'Fijados', fijados));
  for (const [e, titulo] of Object.entries(PLURAL)) {
    const suyos = clips.filter((c) => sentidos(c.momentos).includes(e as Emocion));
    if (suyos.length >= SE_REPITE) lista.push(reunir(EMOCION[e as Emocion][1], titulo, suyos));
  }
  return lista;
}

const cuantos = (n: number) => `${num(n)} ${n === 1 ? 'clip' : 'clips'}`;

export function Escudo({ g, logo }: { g: Pick<Galeria, 'id' | 'nombre'>; logo?: Logo }) {
  return <span class="escudo">{logo ? <img src={logo.imagen} alt="" /> : g.id === FIJADOS ? <Fijar on /> : <b>{/\p{Emoji_Presentation}/u.test(g.id) ? g.id : g.nombre[0]}</b>}</span>;
}

function Portal({ g, logo, elegida, abrir }: { g: Galeria; logo?: Logo; elegida: boolean; abrir: () => void }) {
  const mejores = useMemo(() => [...g.clips].sort((a, b) => puntaje(b) - puntaje(a)).slice(0, 3), [g]);
  return (
    <button class="portal" style={{ '--jc': logo?.color, viewTransitionName: elegida ? 'galeria' : undefined }} onClick={abrir}>
      <span class="abanico">{mejores.map((c) => <Foto key={c.ruta} clip={c} />)}</span>
      <span class="letrero">
        <Escudo g={g} logo={logo} />
        <span class="crece"><strong class="corta">{g.nombre}</strong><span class="sua">{cuantos(g.clips.length)}, {largo(g.segundos)}</span></span>
      </span>
    </button>
  );
}

/** Una puerta por juego. Al pasar el cursor, sus mejores clips se abren como un abanico. */
export function Galerias({ lista, logos, elegida, abrir }: { lista: Galeria[]; logos: Record<string, Logo>; elegida: string; abrir: (id: string) => void }) {
  const [todas, setTodas] = useState(false);
  const sobran = lista.length - A_LA_VISTA;
  return (
    <section class="col galerias" aria-label="Galerías">
      <div class="fila">
        <h2 class="grande-h">Galerías</h2>
        {sobran > 0 && <button class="sua" onClick={() => setTodas(!todas)}>{todas ? 'Ver menos' : `Ver ${sobran} más`}</button>}
      </div>
      <div class="portales">
        {(todas ? lista : lista.slice(0, A_LA_VISTA)).map((g) => <Portal key={g.id} g={g} logo={logos[g.id]} elegida={g.id === elegida} abrir={() => abrir(g.id)} />)}
      </div>
    </section>
  );
}

const DIAS = 28;

/** Cuántos clips dejó cada día. */
function Dias({ clips }: { clips: Clip[] }) {
  const cuenta = useMemo(() => {
    const hoy = new Date();
    const dia = (d: Date) => Math.round(Date.UTC(d.getFullYear(), d.getMonth(), d.getDate()) / 86_400_000);
    const fin = dia(hoy);
    const n = Array<number>(DIAS).fill(0);
    for (const c of clips) {
      const i = DIAS - 1 - (fin - dia(new Date(c.fecha)));
      if (i >= 0 && i < DIAS) n[i]++;
    }
    return n;
  }, [clips]);
  const tope = Math.max(...cuenta);
  if (!tope) return null;
  return (
    <div class="dias" role="img" aria-label={`${cuantos(cuenta.reduce((a, b) => a + b))} en los últimos ${DIAS} días`}>
      <div>{cuenta.map((n, i) => <i key={i} class={n === tope ? 'tope' : n ? 'si' : ''} style={{ '--v': n / tope }} />)}</div>
      <span class="sua">Últimos {DIAS} días</span>
    </div>
  );
}

/** La entrada a la galería de un juego. */
export function Cabeza({ g, logo, volver, verLoMejor }: { g: Galeria; logo?: Logo; volver: () => void; verLoMejor: () => void }) {
  const atras = useRef<HTMLButtonElement>(null);
  // La puerta que se tocó ya no está: el teclado sigue desde aquí.
  useEffect(() => atras.current!.focus({ preventScroll: true, focusVisible: false } as FocusOptions), [g.id]);
  const mejor = useMemo(() => g.clips.reduce((a, b) => (puntaje(b) > puntaje(a) ? b : a), g.clips[0]), [g]);
  return (
    <section class="entrada-g" style={{ '--jc': logo?.color, viewTransitionName: 'galeria' }}>
      {mejor && <Foto key={mejor.ruta} clip={mejor} clase="fondo-g" />}
      <button ref={atras} class="icono borde" aria-label="Volver a todas las galerías" title="Volver (Esc)" onClick={volver}><Icono de="volver" /></button>
      <Escudo g={g} logo={logo} />
      <div class="crece">
        <h1>{g.nombre}</h1>
        <p class="sua">{cuantos(g.clips.length)}, {largo(g.segundos)}, {peso(g.bytes / 1e6)}</p>
      </div>
      <Dias clips={g.clips} />
      {g.clips.length > 1 && <button class="principal" onClick={verLoMejor}><Icono de="carrete" lado={18} />Lo mejor, seguido</button>}
    </section>
  );
}

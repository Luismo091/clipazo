import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'preact/hooks';
import { api } from './api';
import { Carrete } from './Carrete';
import { Cinta } from './Cinta';
import { Acciones, type Que, type Tarea } from './Compartir';
import { Segmento } from './Controles';
import { alInstante, aparecer, conTransicion, useAcomodo } from './efectos';
import { Emblema } from './Emblema';
import { useFoto } from './Foto';
import { Cabeza, FIJADOS, galerias, Galerias } from './Galerias';
import { Fijar, Icono, Marca, Play } from './Iconos';
import { iluminar } from './Luz';
import { mejorMomento } from './miniaturas';
import { Onda } from './Onda';
import { Portada } from './Portada';
import type { Ajustes, Clip, Estado, Logo } from './tipos';
import { destacados, deTuVoz, hace, limitar, nombre, puntaje, reloj } from './util';

/** Tarjetas que se agregan cada vez que te acercas al final. */
const TANDA = 24;
const NADA: Clip[] = [];

interface Props {
  /** Está detrás de otra vista: conserva su lugar y no se dibuja. */
  oculta: boolean;
  /** Sube cuando se pide volver al inicio desde la barra. */
  alInicio: number;
  clips?: Clip[];
  estado?: Estado;
  ajustes: Ajustes;
  logos: Record<string, Logo>;
  /** El clip que se está eliminando. */
  seVa?: string;
  guardados: number;
  /** El último clip que se abrió: su tarjeta es la que se transforma en el editor. */
  abierto?: string;
  cambiar: (a: Ajustes) => void;
  guardar: (segundos: number) => void;
  abrir: (c: Clip) => void;
  editarClip: (ruta: string, cambio: { fijado: boolean }) => void;
  tarea?: Tarea;
  compartir: (c: Clip, que: Que) => void;
  mostrar: (c: Clip) => void;
  borrar: (c: Clip) => void;
}

function Tarjeta({ clip: c, logo, primera, tam, conJuego, abierto, nueva, seVa, abrir, fijar, ...p }: Pick<Props, 'tarea' | 'compartir' | 'mostrar' | 'borrar'> & { clip: Clip; logo?: Logo; seVa: boolean; primera: boolean; tam: string; conJuego: boolean; abierto: boolean; nueva: boolean; abrir: () => void; fijar: () => void }) {
  const raiz = useRef<HTMLElement>(null);
  const imagen = useRef<HTMLImageElement>(null);
  const video = useRef<HTMLVideoElement>(null);
  const avance = useRef<HTMLElement>(null);
  const espera = useRef<number>(undefined);
  const src = useFoto(c, raiz);
  const [mira, setMira] = useState(false);
  const [corre, setCorre] = useState(false);

  useEffect(() => {
    if (!mira) return;
    const v = video.current!;
    const inicio = limitar(mejorMomento(c) - 3, 0, c.segundos);
    v.currentTime = inicio;
    v.play().catch(() => {});
    let id = 0;
    const paso = () => {
      if (avance.current) avance.current.style.transform = `translateX(${(v.currentTime / c.segundos) * 100}%)`;
      id = requestAnimationFrame(paso);
    };
    id = requestAnimationFrame(paso);
    return () => {
      cancelAnimationFrame(id);
      setCorre(false);
      // Soltar el archivo: si no, Windows no deja eliminarlo.
      v.removeAttribute('src');
      v.load();
    };
  }, [mira]);

  const entrar = () => {
    if (imagen.current) iluminar(imagen.current);
    clearTimeout(espera.current);
    espera.current = window.setTimeout(() => setMira(true), 160);
  };
  const salir = () => {
    clearTimeout(espera.current);
    setMira(false);
  };
  useEffect(() => () => clearTimeout(espera.current), []);

  const pc = (t: number) => `${limitar((t / c.segundos) * 100, 0, 100)}%`;
  const t = deTuVoz(c).map((m) => m.t);
  const jugada = t.length ? { left: pc(Math.min(...t) - 3), right: `calc(100% - ${pc(Math.max(...t) + 3)})` } : undefined;
  return (
    <article ref={raiz} data-ruta={c.ruta} class={`carta ${tam} ${nueva ? 'nueva' : ''} ${seVa ? 'se-va' : ''}`} style={{ viewTransitionName: abierto ? 'clip' : undefined, '--jc': logo?.color }} onPointerEnter={entrar} onPointerLeave={salir}>
      {src && <img ref={imagen} src={src} alt="" loading={primera ? 'eager' : 'lazy'} decoding="async" onLoad={(e) => { aparecer(e.currentTarget); if (primera) iluminar(e.currentTarget); }} />}
      {mira && <video ref={video} class={corre ? 'corre' : ''} src={api.video(c.ruta)} muted loop preload="auto" tabIndex={-1} onPlaying={() => setCorre(true)} />}
      <button class="abrir" aria-label={`Editar ${nombre(c)}`} onClick={() => { salir(); abrir(); }}>
        <span class="meta">{conJuego && <>{logo && <img src={logo.imagen} alt="" />}{c.juego}<i /></>}{hace(c.fecha)}</span>
        <strong class="corta">{nombre(c)}</strong>
        <span class="base"><span class="dura">{reloj(c.segundos)}</span>{c.automatico && <span class="dura">Automático</span>}<span class="ver"><Play /></span></span>
        <span class={`recorrido ${c.onda ? 'suena' : ''}`}>
          {c.onda && <Onda de={c.onda} />}
          {jugada && <i class="jugada" style={jugada} />}
          <i class="avance" ref={avance} />
          {c.momentos.map((m, i) => <span key={i} class={`m-${m.tipo}`} style={{ left: pc(m.t) }}><Marca tipo={m.tipo} emocion={m.emocion} lado={22} /></span>)}
        </span>
      </button>
      <button class="icono fijo" aria-pressed={c.fijado} aria-label={`${c.fijado ? 'Quitar de fijados' : 'Fijar'}: ${nombre(c)}`} onClick={fijar}><Fijar on={c.fijado} /></button>
      <Acciones clip={c} {...p} borrar={(x) => { salir(); p.borrar(x); }} />
    </article>
  );
}

type Orden = 'recientes' | 'mejores' | 'largos';
const ORDENES: [Orden, string][] = [['recientes', 'Recientes'], ['mejores', 'Mejores'], ['largos', 'Largos']];
const COMPARA: Record<Orden, (a: Clip, b: Clip) => number> = {
  recientes: (a, b) => b.fecha - a.fecha,
  mejores: (a, b) => puntaje(b) - puntaje(a) || b.fecha - a.fecha,
  largos: (a, b) => b.segundos - a.segundos,
};
/** De cada nueve clips, el mejor sale grande: uno a la izquierda, el siguiente a la derecha. */
const MOSAICO = 9;
function grandes(clips: Clip[]) {
  const s = new Map<string, string>();
  for (let i = 0; i + 2 < clips.length; i += MOSAICO) s.set(clips.slice(i, i + MOSAICO).reduce((a, b) => (puntaje(b) > puntaje(a) ? b : a)).ruta, (i / MOSAICO) % 2 ? 'grande derecha' : 'grande');
  return s;
}
/** Cuántos entran en "Lo mejor, seguido": unos dos minutos. */
const EN_CARRETE = 20;

export function Biblioteca(p: Props) {
  /** Vacío es el inicio; si no, la galería abierta. */
  const [galeria, setGaleria] = useState('');
  /** La última que se abrió: al volver, su puerta es la que se transforma. */
  const [elegida, setElegida] = useState('');
  const [orden, setOrden] = useState<Orden>('recientes');
  const [busca, setBusca] = useState('');
  const [tope, setTope] = useState(TANDA);
  const [carrete, setCarrete] = useState<Clip[]>();
  const [desdePortada, setDesdePortada] = useState(false);
  const raiz = useRef<HTMLElement>(null);
  const altura = useRef(0);
  const final = useRef<HTMLElement>(null);
  const conocidas = useRef<Set<string>>(undefined);
  const clips = p.clips ?? NADA;
  const lista = useMemo(() => galerias(clips), [clips]);
  const portada = useMemo(() => destacados(clips), [clips]);
  const actual = lista.find((g) => g.id === galeria);
  const q = busca.trim().toLowerCase();
  const todos = useMemo(
    () => (actual?.clips ?? clips).filter((c) => `${nombre(c)} ${c.juego}`.toLowerCase().includes(q)).sort(COMPARA[orden]),
    [clips, actual, q, orden],
  );
  const ver = todos.slice(0, tope);
  const enGrande = useMemo(() => grandes(todos), [todos]);
  const antes = conocidas.current;
  useEffect(() => {
    if (p.clips) conocidas.current = new Set(p.clips.map((c) => c.ruta));
  }, [p.clips]);
  useEffect(() => {
    const o = new IntersectionObserver(([e]) => e.isIntersecting && setTope((n) => n + TANDA), { root: raiz.current, rootMargin: '900px' });
    if (todos.length > tope) o.observe(final.current!);
    return () => o.disconnect();
  }, [todos.length > tope, tope]);

  const entrar = (id: string) => {
    if (id === galeria) return;
    if (!galeria) altura.current = raiz.current!.scrollTop;
    alInstante(() => setElegida(id || galeria));
    conTransicion(() => {
      setGaleria(id);
      setBusca('');
      setTope(TANDA);
    });
  };
  // Cada galería empieza arriba; el inicio queda donde lo dejaste.
  useLayoutEffect(() => void raiz.current!.scrollTo(0, galeria ? 0 : altura.current), [galeria]);
  // Si se fue el último clip de una galería, no hay nada que mostrar en ella.
  useEffect(() => {
    if (p.clips && galeria && !actual) setGaleria('');
  }, [p.clips, galeria, actual]);
  useEffect(() => {
    if (!p.alInicio) return;
    if (galeria) entrar('');
    else raiz.current!.scrollTo({ top: 0, behavior: 'smooth' });
  }, [p.alInicio]);
  const atras = useRef<() => void>(() => {});
  atras.current = () => {
    if (!p.oculta && !carrete && galeria && !document.querySelector(':popover-open')) entrar('');
  };
  useEffect(() => {
    const tecla = (e: KeyboardEvent) => e.key === 'Escape' && !(e.target instanceof HTMLInputElement) && atras.current();
    // El botón lateral del ratón vuelve, como en un navegador.
    const boton = (e: MouseEvent) => e.button === 3 && atras.current();
    addEventListener('keydown', tecla);
    addEventListener('mouseup', boton);
    return () => {
      removeEventListener('keydown', tecla);
      removeEventListener('mouseup', boton);
    };
  }, []);

  const abrir = (c: Clip, deLaPortada: boolean) => {
    alInstante(() => setDesdePortada(deLaPortada));
    p.abrir(c);
  };
  const seguido = (l: Clip[]) => setCarrete([...l].sort(COMPARA.mejores).slice(0, EN_CARRETE));

  const rejilla = useRef<HTMLDivElement>(null);
  useAcomodo(rejilla, ver.map((c) => c.ruta).join('|'), galeria);
  // El estado del motor cambia cada segundo; las tarjetas solo se revisan si cambió algo suyo.
  const vivo = useRef({ p, abrir, entrar });
  vivo.current = { p, abrir, entrar };
  const tarjetas = useMemo(
    () => ver.map((c, i) => (
      <Tarjeta
        key={c.ruta}
        clip={c}
        logo={p.logos[c.juego]}
        primera={i === 0 && !!galeria}
        tam={enGrande.get(c.ruta) ?? ''}
        conJuego={!galeria || galeria === FIJADOS}
        abierto={c.ruta === p.abierto && !desdePortada}
        nueva={!!antes && !antes.has(c.ruta)}
        seVa={c.ruta === p.seVa}
        abrir={() => vivo.current.abrir(c, false)}
        fijar={() => vivo.current.p.editarClip(c.ruta, { fijado: !c.fijado })}
        tarea={p.tarea}
        compartir={(x, que) => vivo.current.p.compartir(x, que)}
        mostrar={(x) => vivo.current.p.mostrar(x)}
        borrar={(x) => vivo.current.p.borrar(x)}
      />
    )),
    [todos, tope, p.logos, p.abierto, p.seVa, p.tarea, desdePortada],
  );
  const inicio = !galeria && !q;
  const quieto = !!p.estado?.juego || !!carrete || p.oculta;
  const origen = desdePortada ? p.abierto : undefined;
  const destacada = useMemo(
    () => inicio && portada.length > 0 && <Portada clips={portada} logos={p.logos} quieto={quieto} seVa={p.seVa} origen={origen} abrir={(c) => vivo.current.abrir(c, true)} verLoMejor={() => seguido(clips)} />,
    [inicio, portada, p.logos, quieto, p.seVa, origen],
  );
  const puertas = useMemo(() => inicio && lista.length > 0 && <Galerias lista={lista} logos={p.logos} elegida={elegida} abrir={(id) => vivo.current.entrar(id)} />, [inicio, lista, p.logos, elegida]);

  return (
    <main class="biblioteca" ref={raiz} hidden={p.oculta}>
      <div class="cinta-caja" hidden={!!galeria}>
        <Cinta estado={p.estado} ajustes={p.ajustes} logo={p.logos[p.estado?.juego ?? '']} guardados={p.guardados} cambiar={p.cambiar} guardar={p.guardar} />
      </div>
      {actual && <Cabeza g={actual} logo={p.logos[actual.id]} volver={() => entrar('')} verLoMejor={() => seguido(actual.clips)} />}
      {destacada}
      {puertas}
      {clips.length > 0 && (
        <div class="fila filtros">
          {!galeria && <h2 class="grande-h">{q ? 'Resultados' : 'Todos los clips'}</h2>}
          <Segmento titulo="Orden" valor={orden} valores={ORDENES} poner={(o) => { setOrden(o); setTope(TANDA); }} />
          <label class="buscar"><Icono de="buscar" /><input type="search" aria-label="Buscar clips" placeholder={actual ? `Buscar en ${actual.nombre}…` : 'Buscar clips…'} value={busca} onInput={(e) => setBusca(e.currentTarget.value)} /></label>
        </div>
      )}
      {p.clips && !ver.length && (
        clips.length ? <p class="vacio sua">Ningún clip coincide con lo que buscas.</p> : (
          <div class="estreno">
            <Emblema vivo guardados={0} />
            <h1>Tu primera jugada va aquí</h1>
            <p class="sua">Abre VALORANT, Fortnite u otro juego y presiona {p.ajustes.atajos.guardar} cuando pase algo bueno.</p>
          </div>
        )
      )}
      <div class="rejilla" ref={rejilla}>{tarjetas}</div>
      <i ref={final} />
      {carrete && <Carrete clips={carrete} logos={p.logos} cerrar={() => setCarrete(undefined)} abrir={(c) => { setCarrete(undefined); abrir(c, false); }} />}
    </main>
  );
}

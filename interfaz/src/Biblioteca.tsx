import { useEffect, useRef, useState } from 'preact/hooks';
import { api } from './api';
import { Cinta } from './Cinta';
import { Acciones, type Que, type Tarea } from './Compartir';
import { Fijar, Icono, Marca, Play } from './Iconos';
import { iluminar } from './Luz';
import { mejorMomento, miniatura, yaHecha } from './miniaturas';
import { Onda } from './Onda';
import type { Ajustes, Clip, Estado } from './tipos';
import { deTuVoz, hace, limitar, nombre, reloj } from './util';

interface Props {
  clips?: Clip[];
  estado?: Estado;
  ajustes: Ajustes;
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

function Tarjeta({ clip: c, primera, abierto, nueva, abrir, fijar, ...p }: Pick<Props, 'tarea' | 'compartir' | 'mostrar' | 'borrar'> & { clip: Clip; primera: boolean; abierto: boolean; nueva: boolean; abrir: () => void; fijar: () => void }) {
  const raiz = useRef<HTMLElement>(null);
  const imagen = useRef<HTMLImageElement>(null);
  const video = useRef<HTMLVideoElement>(null);
  const avance = useRef<HTMLElement>(null);
  const espera = useRef<number>(undefined);
  const [src, setSrc] = useState(() => yaHecha(c));
  const [mira, setMira] = useState(false);
  const [corre, setCorre] = useState(false);

  // La imagen se saca del video solo si la tarjeta llega a verse.
  useEffect(() => {
    if (src) return;
    const o = new IntersectionObserver(([e]) => {
      if (!e.isIntersecting) return;
      o.disconnect();
      miniatura(c).then(setSrc).catch(() => {});
    }, { rootMargin: '300px' });
    o.observe(raiz.current!);
    return () => o.disconnect();
  }, [src]);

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
    <article ref={raiz} class={`carta ${nueva ? 'nueva' : ''}`} style={{ viewTransitionName: abierto ? 'clip' : undefined }} onPointerEnter={entrar} onPointerLeave={salir}>
      {src && <img ref={imagen} src={src} alt="" loading={primera ? 'eager' : 'lazy'} decoding="async" onLoad={(e) => primera && iluminar(e.currentTarget)} />}
      {mira && <video ref={video} class={corre ? 'corre' : ''} src={api.video(c.ruta)} muted loop preload="auto" tabIndex={-1} onPlaying={() => setCorre(true)} />}
      <button class="abrir" aria-label={`Editar ${nombre(c)}`} onClick={() => { salir(); abrir(); }}>
        <span class="meta">{c.juego}<i />{hace(c.fecha)}{c.automatico && <><i />Automático</>}</span>
        <strong class="corta">{nombre(c)}</strong>
        <span class="base"><span class="dura">{reloj(c.segundos)}</span><span class="ver"><Play /></span></span>
        <span class={`recorrido ${c.onda ? 'suena' : ''}`}>
          {c.onda && <Onda de={c.onda} />}
          {jugada && <i class="jugada" style={jugada} />}
          <i class="avance" ref={avance} />
          {c.momentos.map((m, i) => <span key={i} class={`m-${m.tipo}`} style={{ left: pc(m.t) }}><Marca tipo={m.tipo} lado={22} /></span>)}
        </span>
      </button>
      <button class="icono fijo" aria-pressed={c.fijado} aria-label={`${c.fijado ? 'Quitar de fijados' : 'Fijar'}: ${nombre(c)}`} onClick={fijar}><Fijar on={c.fijado} /></button>
      <Acciones clip={c} {...p} borrar={(x) => { salir(); p.borrar(x); }} />
    </article>
  );
}

export function Biblioteca(p: Props) {
  const [filtro, setFiltro] = useState('');
  const [busca, setBusca] = useState('');
  const conocidas = useRef<Set<string>>(undefined);
  const clips = p.clips ?? [];
  const juegos = [...new Set(clips.map((c) => c.juego))].sort();
  const q = busca.trim().toLowerCase();
  const ver = clips.filter((c) => (!filtro || (filtro === '*' ? c.fijado : c.juego === filtro)) && `${nombre(c)} ${c.juego}`.toLowerCase().includes(q));
  const antes = conocidas.current;
  useEffect(() => {
    if (p.clips) conocidas.current = new Set(p.clips.map((c) => c.ruta));
  }, [p.clips]);
  const boton = (id: string, texto: string) => <button key={id} class="borde pildora" aria-pressed={filtro === id} onClick={() => setFiltro(id)}>{texto}</button>;

  return (
    <main class="biblioteca">
      <Cinta estado={p.estado} ajustes={p.ajustes} guardados={p.guardados} cambiar={p.cambiar} guardar={p.guardar} />
      <div class="fila filtros">
        <h1>Tus clips</h1>
        {boton('', 'Todos')}
        {boton('*', 'Fijados')}
        {juegos.map((j) => boton(j, j))}
        <label class="buscar"><Icono de="buscar" /><input type="search" aria-label="Buscar clips" placeholder="Buscar clips…" value={busca} onInput={(e) => setBusca(e.currentTarget.value)} /></label>
      </div>
      {p.clips && !ver.length && (
        <p class="vacio sua">
          {clips.length ? 'Ningún clip coincide. Cambia el filtro o la búsqueda.' : `Aquí van a aparecer tus clips. Abre VALORANT, Fortnite u otro juego y presiona ${p.ajustes.atajos.guardar} cuando pase algo bueno.`}
        </p>
      )}
      <div class="rejilla">
        {ver.map((c, i) => (
          <Tarjeta key={c.ruta} clip={c} primera={i === 0} abierto={c.ruta === p.abierto} nueva={!!antes && !antes.has(c.ruta)} abrir={() => p.abrir(c)} fijar={() => p.editarClip(c.ruta, { fijado: !c.fijado })} tarea={p.tarea} compartir={p.compartir} mostrar={p.mostrar} borrar={p.borrar} />
        ))}
      </div>
    </main>
  );
}

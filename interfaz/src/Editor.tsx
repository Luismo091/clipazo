import { useEffect, useRef, useState } from 'preact/hooks';
import { api } from './api';
import { BotonCompartir, type Que, type Tarea } from './Compartir';
import { Rango } from './Controles';
import { Fijar, Icono, Marca, MOMENTO, Play, Visto } from './Iconos';
import { seguir } from './Luz';
import { Marcagua, yaMarcado } from './Marcagua';
import { yaHecha } from './miniaturas';
import { Onda } from './Onda';
import type { Ajustes, Clip, Formato } from './tipos';
import { deTuVoz, fino, hace, limitar, mbPorSegundo, nombre, num, peso, reloj } from './util';

interface Props {
  clip: Clip;
  volver: () => void;
  editarClip: (ruta: string, cambio: { titulo?: string; fijado?: boolean }) => void;
  borrar: () => void;
  fallo: (e: unknown) => void;
  exportado: (ruta: string) => void;
  abrirEdit: (ruta: string) => Promise<void>;
  limite: number;
  marca: Ajustes['marca'];
  tarea?: Tarea;
  compartir: (c: Clip, que: Que) => void;
  analizado: (ruta: string, datos: Pick<Clip, 'momentos' | 'onda'>) => void;
}

const FORMAS: [Formato, string, string][] = [['completo', 'Completo', '16 / 9'], ['vertical', 'Vertical', '9 / 16'], ['cuadrado', 'Cuadrado', '1 / 1']];

/** Dibuja ocho cuadros del clip con un solo video oculto. */
function Tira({ clip }: { clip: Clip }) {
  const ref = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const lienzo = ref.current!;
    const c = lienzo.getContext('2d')!;
    const v = document.createElement('video');
    let vivo = true;
    v.muted = true;
    v.preload = 'auto';
    v.src = api.video(clip.ruta);
    const ir = (t: number) => new Promise<void>((r) => {
      v.onseeked = () => r();
      v.currentTime = t;
    });
    v.onloadeddata = async () => {
      const w = lienzo.width / 8;
      const h = lienzo.height;
      for (let i = 0; i < 8 && vivo; i++) {
        await ir(((i + 0.5) * v.duration) / 8);
        if (!vivo) return;
        const e = Math.max(w / v.videoWidth, h / v.videoHeight);
        const [a, b] = [w / e, h / e];
        c.drawImage(v, (v.videoWidth - a) / 2, (v.videoHeight - b) / 2, a, b, i * w, 0, w, h);
      }
      if (vivo) v.removeAttribute('src');
    };
    return () => {
      vivo = false;
      v.removeAttribute('src');
      v.load();
    };
  }, [clip.ruta]);
  return <canvas ref={ref} width={1200} height={96} aria-hidden="true" />;
}

export function Editor({ clip: c, volver, editarClip, borrar, fallo, exportado, abrirEdit, limite, marca, tarea, compartir, analizado }: Props) {
  const seg = c.segundos;
  const video = useRef<HTMLVideoElement>(null);
  const [titulo, setTitulo] = useState(c.titulo);
  const [ini, setIni] = useState(0);
  const [fin, setFin] = useState(seg);
  const [pos, setPos] = useState(0);
  const [corre, setCorre] = useState(false);
  const [formato, setFormato] = useState<Formato>('completo');
  const [texto, setTexto] = useState('');
  const [equipo, setEquipo] = useState({ vol: 100, mudo: false });
  const [micro, setMicro] = useState({ vol: 100, mudo: false });
  const [liviano, setLiviano] = useState(false);
  const [conMarca, setConMarca] = useState(true);
  const [ocupado, setOcupado] = useState<'exportar' | 'edit'>();
  const [listo, setListo] = useState(false);
  const [busca, setBusca] = useState(false);

  // Los clips anteriores a la línea de sonido la reciben la primera vez que se abren.
  useEffect(() => {
    if (c.onda || c.pistas < 3) return;
    setBusca(true);
    api.analizar(c.ruta).then((d) => analizado(c.ruta, d)).catch(() => {}).finally(() => setBusca(false));
  }, []);

  // Cualquier cambio invalida el "listo" anterior.
  useEffect(() => setListo(false), [ini, fin, formato, texto, equipo, micro, liviano, conMarca]);

  // Al soltar el video se libera el archivo, para poder eliminarlo o moverlo.
  useEffect(() => {
    const v = video.current!;
    const apagar = seguir(v);
    return () => {
      apagar();
      v.removeAttribute('src');
      v.load();
    };
  }, []);

  useEffect(() => {
    if (!corre) return;
    let id = 0;
    const paso = () => {
      const v = video.current;
      if (!v) return;
      if (v.currentTime >= fin) {
        v.pause();
        setPos(fin);
        return;
      }
      setPos(v.currentTime);
      id = requestAnimationFrame(paso);
    };
    id = requestAnimationFrame(paso);
    return () => cancelAnimationFrame(id);
  }, [corre, fin]);

  const saltar = (t: number) => {
    const v = limitar(t, 0, seg);
    setPos(v);
    video.current!.currentTime = v;
  };
  const reproducir = () => {
    const v = video.current!;
    if (!v.paused) return v.pause();
    if (pos >= fin - 0.05 || pos < ini) saltar(ini);
    v.play().catch(fallo);
  };
  const recortar = () => {
    const t = deTuVoz(c).map((m) => m.t);
    const a = Math.max(0, Math.min(...t) - 3);
    setIni(a);
    setFin(Math.min(seg, Math.max(...t) + 3));
    saltar(a);
  };
  const mudos = equipo.mudo && (c.pistas < 3 || micro.mudo);
  const vol = (p: typeof equipo) => (p.mudo ? 0 : p.vol / 100);
  const admiteMarca = marca.activa && !yaMarcado(c, formato);
  const lleva = admiteMarca && conMarca;
  const intacto = !lleva && formato === 'completo' && !texto.trim() && vol(equipo) === 1 && vol(micro) === 1;
  const dura = fin - ini;
  const crudo = dura * (c.bytes / 1e6 / seg || mbPorSegundo(20));

  const trabajar = async (que: 'exportar' | 'edit', hacer: () => Promise<void>) => {
    setOcupado(que);
    try {
      await hacer();
    } catch (e) {
      fallo(e);
    }
    setOcupado(undefined);
  };
  const exportar = () =>
    trabajar('exportar', async () => {
      const salida = await api.exportar(c.ruta, { ini, fin, formato, texto, equipo: vol(equipo), microfono: vol(micro), max_mb: liviano ? limite : null, marca: lleva });
      setListo(true);
      exportado(salida);
    });

  const teclas = useRef<(e: KeyboardEvent) => void>(() => {});
  teclas.current = (e) => {
    const en = e.target as HTMLElement;
    const escribe = en instanceof HTMLInputElement && en.type !== 'range';
    if (escribe || e.ctrlKey || e.altKey || e.metaKey) return;
    // Un control enfocado conserva sus propias teclas.
    if (en instanceof HTMLInputElement && e.key.startsWith('Arrow')) return;
    if (en instanceof HTMLButtonElement && (e.key === ' ' || e.key === 'Enter')) return;
    const paso = e.shiftKey ? 1 : 5;
    const hacer: Record<string, () => void> = {
      ' ': reproducir,
      k: reproducir,
      ArrowLeft: () => saltar(pos - paso),
      ArrowRight: () => saltar(pos + paso),
      ',': () => saltar(pos - 1 / c.fps),
      '.': () => saltar(pos + 1 / c.fps),
      i: () => setIni(limitar(pos, 0, fin - 1)),
      o: () => setFin(limitar(pos, ini + 1, seg)),
      Delete: () => !ocupado && borrar(),
      Escape: volver,
    };
    const h = hacer[e.key.length === 1 ? e.key.toLowerCase() : e.key];
    if (!h) return;
    e.preventDefault();
    h();
  };
  useEffect(() => {
    const oir = (e: KeyboardEvent) => teclas.current(e);
    addEventListener('keydown', oir);
    return () => removeEventListener('keydown', oir);
  }, []);

  const pc = (t: number) => `${(t / seg) * 100}%`;
  const salto = [1, 2, 5, 10, 15, 30, 60].find((n) => seg / n <= 7) ?? 120;
  const razon = formato === 'completo' ? `${c.ancho} / ${c.alto}` : FORMAS.find((f) => f[0] === formato)![2];
  const pistas: [string, typeof equipo, (p: typeof equipo) => void][] = [[c.pistas < 3 ? 'Sonido' : 'Equipo', equipo, setEquipo]];
  if (c.pistas >= 3) pistas.push(['Micrófono', micro, setMicro]);

  return (
    <main class="editor">
      <div class="izq col">
        <div class="fila cabecera">
          <button class="icono borde" aria-label="Volver a tus clips" title="Volver (Esc)" onClick={volver}><Icono de="volver" /></button>
          <div class="crece">
            <input class="titulo" type="text" aria-label="Nombre del clip" maxLength={120} placeholder={nombre(c)} value={titulo} onInput={(e) => setTitulo(e.currentTarget.value)} onBlur={() => titulo.trim() !== c.titulo && editarClip(c.ruta, { titulo: titulo.trim() })} onKeyDown={(e) => e.key === 'Enter' && e.currentTarget.blur()} />
            <div class="sua">{c.juego}, {hace(c.fecha).toLowerCase()}{c.automatico && ', automático'}</div>
          </div>
          <button class="icono" aria-pressed={c.fijado} aria-label={c.fijado ? 'Quitar de fijados' : 'Fijar'} onClick={() => editarClip(c.ruta, { fijado: !c.fijado })}><Fijar on={c.fijado} /></button>
          <button class="icono" aria-label="Eliminar clip" title="Eliminar (Supr)" disabled={!!ocupado} onClick={borrar}><Icono de="borrar" /></button>
        </div>
        <div class="pantalla">
          <div class="toma" style={{ aspectRatio: razon }}>
            <video ref={video} src={api.video(c.ruta)} poster={yaHecha(c)} preload="auto" muted={mudos} onPlay={() => setCorre(true)} onPause={() => setCorre(false)} onError={() => fallo('No se pudo abrir el video de este clip')} onClick={reproducir} />
            {lleva && <Marcagua de={marca} />}
            {texto.trim() && <div class="rotulo"><span>{texto}</span></div>}
          </div>
        </div>
        <section class="panel linea" aria-label="Línea de tiempo">
          <div class="mandos">
            <span><strong>{fino(pos)}</strong> <span class="sua">de {fino(seg)}</span></span>
            <div class="fila">
              <button class="borde" aria-label="Retroceder 5 segundos" title="Flecha izquierda" onClick={() => saltar(pos - 5)}>−5 s</button>
              <button class="play" aria-label={corre ? 'Pausar' : 'Reproducir'} title="Espacio" onClick={reproducir}><Play corre={corre} /></button>
              <button class="borde" aria-label="Avanzar 5 segundos" title="Flecha derecha" onClick={() => saltar(pos + 5)}>+5 s</button>
            </div>
            <div>{c.momentos.length > 0 && <button class="borde" onClick={recortar}><Icono de="tijera" lado={18} />Recortar jugada</button>}</div>
          </div>
          <div class="pista">
            <div class="regla">
              {Array.from({ length: Math.floor(seg / salto) + 1 }, (_, i) => <span key={i} aria-hidden="true" style={{ left: pc(i * salto) }}>{reloj(i * salto)}</span>)}
              <input class="pos" type="range" aria-label="Posición" min={0} max={seg} step={0.1} value={pos} onInput={(e) => saltar(+e.currentTarget.value)} />
            </div>
            {c.momentos.length > 0 && (
              <div class="marcas">
                {c.momentos.map((m, i) => <button key={i} style={{ left: pc(m.t) }} class={`m-${m.tipo}`} title={`${MOMENTO[m.tipo][0]}, ${reloj(m.t)}`} aria-label={`${MOMENTO[m.tipo][0]} en ${reloj(m.t)}`} onClick={() => saltar(Math.max(0, m.t - 1))}><Marca tipo={m.tipo} /></button>)}
              </div>
            )}
            {c.onda ? (
              <div class="sonido">
                <Onda de={c.onda} />
                {deTuVoz(c).map((m, i) => <i key={i} style={{ left: pc(Math.max(0, m.t - 0.6)), width: pc(2.2), '--f': m.fuerza }} />)}
              </div>
            ) : busca && <div class="sonido busca"><span>Buscando tus reacciones…</span></div>}
            <div class="tira">
              <Tira clip={c} />
              <div class="fuera" style={{ left: 0, width: pc(ini) }} />
              <div class="fuera" style={{ right: 0, left: pc(fin) }} />
              <div class="dentro" style={{ left: pc(ini), width: pc(dura) }} />
              <input class="rec" type="range" aria-label="Inicio del recorte" min={0} max={seg} step={0.1} value={ini} onInput={(e) => { const v = Math.max(0, Math.min(+e.currentTarget.value, fin - 1)); e.currentTarget.value = String(v); setIni(v); saltar(v); }} />
              <input class="rec" type="range" aria-label="Final del recorte" min={0} max={seg} step={0.1} value={fin} onInput={(e) => { const v = Math.min(seg, Math.max(+e.currentTarget.value, ini + 1)); e.currentTarget.value = String(v); setFin(v); saltar(v); }} />
            </div>
            <div class="cabeza" style={{ left: pc(pos) }} />
          </div>
        </section>
      </div>

      <aside class="panel col">
        <h2>Compartir ya</h2>
        <div class="rapido">
          <BotonCompartir clip={c} que="copiar" clase="borde" {...{ tarea, compartir }}>Copiar clip</BotonCompartir>
          <BotonCompartir clip={c} que="discord" clase="borde" {...{ tarea, compartir }}>Discord</BotonCompartir>
          <BotonCompartir clip={c} que="vertical" clase="borde" {...{ tarea, compartir }}>Vertical</BotonCompartir>
        </div>
        <span class="sua nota">Quedan en el portapapeles: pega con Ctrl+V.</span>
        <h2>Ajustar antes</h2>
        <div class="formas" role="group" aria-label="Recorte">
          {FORMAS.map(([id, label, r]) => <button key={id} class="borde" aria-pressed={formato === id} onClick={() => setFormato(id)}><i style={{ aspectRatio: r }} />{label}</button>)}
        </div>
        <label class="col" style={{ gap: 6 }}><h2>Texto</h2><input type="text" maxLength={60} placeholder="Escribe sobre el video" value={texto} onInput={(e) => setTexto(e.currentTarget.value)} /></label>
        <h2>Audio</h2>
        {pistas.map(([label, p, poner]) => (
          <div key={label} class="volumen">
            <span>{label}</span>
            <Rango aria-label={`Volumen: ${label}`} min={0} max={100} value={p.mudo ? 0 : p.vol} onInput={(e) => poner({ vol: +e.currentTarget.value, mudo: false })} />
            <button class="icono" aria-pressed={p.mudo} aria-label={`${p.mudo ? 'Activar' : 'Silenciar'}: ${label}`} onClick={() => poner({ ...p, mudo: !p.mudo })}><Icono de={p.mudo ? 'mudo' : 'sonido'} /></button>
          </div>
        ))}
        {(vol(equipo) !== 1 || vol(micro) !== 1) && !mudos && <span class="sua nota">Estos volúmenes se aplican al exportar.</span>}
        <h2>Guardar como</h2>
        <button class="borde destino" aria-pressed={!liviano} onClick={() => setLiviano(false)}>Calidad original<span class="sua">{intacto ? 'Corta sin recodificar. Puede empezar hasta 1 s antes.' : 'Se vuelve a codificar en la tarjeta gráfica.'}</span></button>
        <button class="borde destino" aria-pressed={liviano} onClick={() => setLiviano(true)}>Liviano para Discord<span class="sua">Se ajusta para pesar menos de {limite} MB.</span></button>
        {admiteMarca && <label class="casilla"><input type="checkbox" checked={conMarca} onChange={(e) => setConMarca(e.currentTarget.checked)} /><strong>Marca de agua</strong></label>}
        {c.pistas >= 3 && c.momentos.length > 0 && (
          <button class={`borde magia ${ocupado === 'edit' ? 'trabaja' : ''}`} title="Cortes, cámara lenta y acercamientos según tus reacciones. El original no se toca." disabled={!!ocupado} onClick={() => trabajar('edit', async () => abrirEdit(await api.crearEdit(c.ruta)))}><Icono de="magia" />{ocupado === 'edit' ? 'Creando el edit…' : 'Crear edit automático'}</button>
        )}
        <div class="cierre col">
        <div class="pie"><span>Dura {num(dura, 1)} s</span><strong style={{ color: 'var(--txt)' }}>{liviano ? `menos de ${limite} MB` : `cerca de ${peso(crudo)}`}</strong></div>
        <button class={`principal ${ocupado === 'exportar' ? 'trabaja' : listo ? 'listo' : ''}`} disabled={!!ocupado} onClick={exportar}>{listo && !ocupado && <Visto />}{ocupado === 'exportar' ? 'Exportando…' : listo ? 'Copiado' : 'Exportar y copiar'}</button>
        </div>
      </aside>
    </main>
  );
}

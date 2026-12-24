import { useEffect, useRef, useState } from 'preact/hooks';
import { api } from './api';
import { BotonCompartir, type Que, type Tarea } from './Compartir';
import { Rango } from './Controles';
import { Fijar, Icono, Visto } from './Iconos';
import { type Cabeza, Linea } from './Linea';
import { seguir } from './Luz';
import { Marcagua, yaMarcado } from './Marcagua';
import { yaHecha } from './miniaturas';
import { Rotulo } from './Rotulo';
import type { Ajustes, Clip, Emocion, Formato } from './tipos';
import { deTuVoz, hace, limitar, mbPorSegundo, nombre, num, peso } from './util';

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
  const cabeza = useRef<Cabeza>({ t: 0, pintar: () => {} }).current;
  /** Un salto que espera a que termine el anterior. */
  const pedido = useRef<number | undefined>(undefined);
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

  // Los clips anteriores a la línea de sonido, o a las emociones, las reciben al abrirse.
  useEffect(() => {
    if (c.pistas < 3 || (c.onda && !c.momentos.some((m) => m.tipo === 'voz' && !m.emocion))) return;
    setBusca(true);
    api.analizar(c.ruta).then((d) => analizado(c.ruta, d)).catch(() => {}).finally(() => setBusca(false));
  }, []);

  // Cualquier cambio invalida el "listo" anterior.
  useEffect(() => setListo(false), [ini, fin, formato, texto, equipo, micro, liviano, conMarca]);

  // Al soltar el video se libera el archivo, para poder eliminarlo o moverlo.
  useEffect(() => {
    const v = video.current!;
    const apagar = seguir(v);
    const llego = () => {
      if (pedido.current !== undefined) v.currentTime = pedido.current;
      pedido.current = undefined;
    };
    v.addEventListener('seeked', llego);
    return () => {
      apagar();
      v.removeEventListener('seeked', llego);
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
      const t = pedido.current ?? v.currentTime;
      if (t >= fin) v.pause();
      cabeza.pintar(Math.min(t, fin));
      if (t >= fin) return;
      id = requestAnimationFrame(paso);
    };
    id = requestAnimationFrame(paso);
    return () => cancelAnimationFrame(id);
  }, [corre, fin]);

  const saltar = (t: number) => {
    const v = limitar(t, 0, seg);
    cabeza.pintar(v);
    // Al arrastrar llegan más saltos de los que el video alcanza a mostrar: solo cuenta el último.
    if (video.current!.seeking) pedido.current = v;
    else video.current!.currentTime = v;
  };
  const reproducir = () => {
    const v = video.current!;
    if (!v.paused) return v.pause();
    if (cabeza.t >= fin - 0.05 || cabeza.t < ini) saltar(ini);
    v.play().catch(fallo);
  };
  const corregir = (t: number, emocion: Emocion | null) => void api.corregir(c.ruta, t, emocion).then((d) => analizado(c.ruta, d)).catch(fallo);
  /** Al momento anterior o al siguiente, un segundo antes para verlo llegar. */
  const irAMomento = (lado: 1 | -1) => {
    const t = deTuVoz(c).map((m) => Math.max(0, m.t - 1));
    const a = lado > 0 ? t.find((x) => x > cabeza.t + 0.05) : t.findLast((x) => x < cabeza.t - 0.4);
    if (a !== undefined) saltar(a);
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
    if (en instanceof HTMLInputElement && !en.matches('.pos') && e.key.startsWith('Arrow')) return;
    if (document.querySelector(':popover-open')) return;
    if (en instanceof HTMLButtonElement && (e.key === ' ' || e.key === 'Enter')) return;
    const paso = e.shiftKey ? 1 : 5;
    const hacer: Record<string, () => void> = {
      ' ': reproducir,
      k: reproducir,
      ArrowLeft: () => saltar(cabeza.t - paso),
      ArrowRight: () => saltar(cabeza.t + paso),
      ArrowUp: () => irAMomento(-1),
      ArrowDown: () => irAMomento(1),
      ',': () => saltar(cabeza.t - 1 / c.fps),
      '.': () => saltar(cabeza.t + 1 / c.fps),
      i: () => setIni(limitar(cabeza.t, 0, fin - 1)),
      o: () => setFin(limitar(cabeza.t, ini + 1, seg)),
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

  const razon = formato === 'completo' ? `${c.ancho} / ${c.alto}` : FORMAS.find((f) => f[0] === formato)![2];
  const [ancho, alto] = razon.split('/').map(Number);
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
            <Rotulo texto={texto} razon={ancho / alto} />
          </div>
        </div>
        <Linea clip={c} {...{ cabeza, ini, fin, corre, busca, reproducir, saltar, corregir }} recorte={(a, b) => { setIni(a); setFin(b); }}><Tira clip={c} /></Linea>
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

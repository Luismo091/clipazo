import { useEffect, useRef, useState } from 'preact/hooks';
import { api } from './api';
import { Fijar, MOMENTO } from './Iconos';
import type { Clip, Formato } from './tipos';
import { fino, hora, limitar, mbPorSegundo, nombre, num, peso, reloj } from './util';

interface Props {
  clip: Clip;
  volver: () => void;
  editarClip: (ruta: string, cambio: { titulo?: string; fijado?: boolean }) => void;
  borrar: () => void;
  fallo: (e: unknown) => void;
  abrirEdit: (ruta: string) => Promise<void>;
}

const FORMAS: [Formato, string, string][] = [['completo', 'Completo', '16 / 9'], ['vertical', 'Vertical', '9 / 16'], ['cuadrado', 'Cuadrado', '1 / 1']];
const DISCORD_MB = 10;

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

export function Editor({ clip: c, volver, editarClip, borrar, fallo, abrirEdit }: Props) {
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
  const [ocupado, setOcupado] = useState<'exportar' | 'edit'>();
  const [listo, setListo] = useState(false);

  // Cualquier cambio invalida el "listo" anterior.
  useEffect(() => setListo(false), [ini, fin, formato, texto, equipo, micro, liviano]);

  // Al soltar el video se libera el archivo, para poder eliminarlo o moverlo.
  useEffect(() => {
    const v = video.current!;
    return () => {
      v.removeAttribute('src');
      v.load();
    };
  }, []);

  useEffect(() => {
    if (!corre) return;
    let id = 0;
    const paso = () => {
      const v = video.current!;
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
    const t = c.momentos.map((m) => m.t);
    const a = Math.max(0, Math.min(...t) - 3);
    setIni(a);
    setFin(Math.min(seg, Math.max(...t) + 3));
    saltar(a);
  };
  const mudos = equipo.mudo && (c.pistas < 3 || micro.mudo);
  const vol = (p: typeof equipo) => (p.mudo ? 0 : p.vol / 100);
  const intacto = formato === 'completo' && !texto.trim() && vol(equipo) === 1 && vol(micro) === 1;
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
      await api.exportar(c.ruta, { ini, fin, formato, texto, equipo: vol(equipo), microfono: vol(micro), max_mb: liviano ? DISCORD_MB : null });
      setListo(true);
    });

  const pc = (t: number) => `${(t / seg) * 100}%`;
  const salto = [1, 2, 5, 10, 15, 30, 60].find((n) => seg / n <= 7) ?? 120;
  const razon = formato === 'completo' ? `${c.ancho} / ${c.alto}` : FORMAS.find((f) => f[0] === formato)![2];
  const pistas: [string, typeof equipo, (p: typeof equipo) => void][] = [[c.pistas < 3 ? 'Sonido' : 'Equipo', equipo, setEquipo]];
  if (c.pistas >= 3) pistas.push(['Micrófono', micro, setMicro]);

  return (
    <main class="editor">
      <div class="izq col">
        <div class="fila" style={{ flexWrap: 'nowrap' }}>
          <button class="icono panel" aria-label="Volver a la biblioteca" onClick={volver}><svg width="20" height="20" viewBox="0 0 20 20" aria-hidden="true"><path d="M17 10H4M9 4L3.5 10L9 16" /></svg></button>
          <div class="crece">
            <input class="titulo" type="text" aria-label="Nombre del clip" maxLength={120} placeholder={nombre(c)} value={titulo} onInput={(e) => setTitulo(e.currentTarget.value)} onBlur={() => titulo.trim() !== c.titulo && editarClip(c.ruta, { titulo: titulo.trim() })} onKeyDown={(e) => e.key === 'Enter' && e.currentTarget.blur()} />
            <div class="sua">{c.juego}, {hora(c.fecha)}{c.automatico && ', automático'}</div>
          </div>
          <button class="icono" aria-pressed={c.fijado} aria-label={c.fijado ? 'Quitar de fijados' : 'Fijar'} onClick={() => editarClip(c.ruta, { fijado: !c.fijado })}><Fijar on={c.fijado} /></button>
          <button class="icono" aria-label="Eliminar clip" disabled={!!ocupado} onClick={borrar}><svg width="20" height="20" viewBox="0 0 20 20" aria-hidden="true"><path d="M3 5H17M8 5V2.5H12V5M5 5L6 17.5H14L15 5M8.4 8.5V14M11.6 8.5V14" /></svg></button>
        </div>
        <div class="pantalla">
          <div class="toma" style={{ aspectRatio: razon }}>
            <video ref={video} src={api.video(c.ruta)} preload="auto" muted={mudos} onPlay={() => setCorre(true)} onPause={() => setCorre(false)} onError={() => fallo('No se pudo abrir el video de este clip')} onClick={reproducir} />
            {texto.trim() && <div class="rotulo"><span>{texto}</span></div>}
          </div>
        </div>
        <section class="panel linea" aria-label="Línea de tiempo">
          <div class="mandos">
            <span><strong>{fino(pos)}</strong> <span class="sua">de {fino(seg)}</span></span>
            <div class="fila">
              <button aria-label="Retroceder 5 segundos" onClick={() => saltar(pos - 5)}>−5 s</button>
              <button class="play" aria-label={corre ? 'Pausar' : 'Reproducir'} onClick={reproducir}><svg width="20" height="20" viewBox="0 0 20 20" aria-hidden="true"><path d={corre ? 'M5 3H8.5V17H5ZM11.5 3H15V17H11.5Z' : 'M6 3L17 10L6 17Z'} fill="currentColor" /></svg></button>
              <button aria-label="Avanzar 5 segundos" onClick={() => saltar(pos + 5)}>+5 s</button>
            </div>
            <div>{c.momentos.length > 0 && <button class="borde" onClick={recortar}>Recortar a la jugada</button>}</div>
          </div>
          <div class="pista">
            <div class="regla">
              {Array.from({ length: Math.floor(seg / salto) + 1 }, (_, i) => <span key={i} aria-hidden="true" style={{ left: pc(i * salto) }}>{reloj(i * salto)}</span>)}
              <input class="pos" type="range" aria-label="Posición" min={0} max={seg} step={0.1} value={pos} onInput={(e) => saltar(+e.currentTarget.value)} />
            </div>
            {c.momentos.length > 0 && (
              <div class="marcas">
                {c.momentos.map((m, i) => <button key={i} class="icono" style={{ left: pc(m.t) }} title={MOMENTO[m.tipo][0]} aria-label={`${MOMENTO[m.tipo][0]} en ${reloj(m.t)}`} onClick={() => saltar(m.t)}><svg width="26" height="26" viewBox="0 0 26 26" aria-hidden="true"><circle cx="13" cy="13" r="12.5" /><path d={MOMENTO[m.tipo][1]} /></svg></button>)}
              </div>
            )}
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
        {c.pistas >= 3 && (
          <>
            <button class="borde" disabled={!!ocupado} onClick={() => trabajar('edit', async () => abrirEdit(await api.crearEdit(c.ruta)))}>{ocupado === 'edit' ? 'Creando el edit…' : 'Crear edit automático'}</button>
            <span class="sua" style={{ fontSize: 14 }}>Cortes, cámara lenta y acercamientos según tus reacciones. El original no se toca.</span>
          </>
        )}
        <h2>Recorte</h2>
        <div class="formas" role="group" aria-label="Recorte">
          {FORMAS.map(([id, label, r]) => <button key={id} class="borde" aria-pressed={formato === id} onClick={() => setFormato(id)}><i style={{ aspectRatio: r }} />{label}</button>)}
        </div>
        <label class="col" style={{ gap: 6 }}><h2>Texto</h2><input type="text" maxLength={60} placeholder="Escribe sobre el video" value={texto} onInput={(e) => setTexto(e.currentTarget.value)} /></label>
        <h2>Audio</h2>
        {pistas.map(([label, p, poner]) => (
          <div key={label} class="volumen">
            <span>{label}</span>
            <input type="range" aria-label={`Volumen: ${label}`} min={0} max={100} value={p.mudo ? 0 : p.vol} onInput={(e) => poner({ vol: +e.currentTarget.value, mudo: false })} />
            <button class="icono" aria-pressed={p.mudo} aria-label={`${p.mudo ? 'Activar' : 'Silenciar'}: ${label}`} onClick={() => poner({ ...p, mudo: !p.mudo })}><svg width="22" height="22" viewBox="0 0 22 22" aria-hidden="true"><path d="M3 8.5H6.5L11 4.5V17.5L6.5 13.5H3Z" fill="currentColor" /><path d={p.mudo ? 'M14 8.5L19 13.5M19 8.5L14 13.5' : 'M14 8.5C15.3 10 15.3 12 14 13.5M16.6 6.2C19.4 9 19.4 13 16.6 15.8'} /></svg></button>
          </div>
        ))}
        {(vol(equipo) !== 1 || vol(micro) !== 1) && !mudos && <span class="sua" style={{ fontSize: 14 }}>Estos volúmenes se aplican al exportar.</span>}
        <h2>Guardar como</h2>
        <button class="borde destino" aria-pressed={!liviano} onClick={() => setLiviano(false)}>Calidad original<span class="sua">{intacto ? 'Corta sin recodificar. Puede empezar hasta 1 s antes.' : 'Se vuelve a codificar en la tarjeta gráfica.'}</span></button>
        <button class="borde destino" aria-pressed={liviano} onClick={() => setLiviano(true)}>Liviano para Discord<span class="sua">Se ajusta para pesar menos de {DISCORD_MB} MB.</span></button>
        <div class="pie"><span>Dura {num(dura, 1)} s</span><strong style={{ color: 'var(--txt)' }}>{liviano ? `menos de ${DISCORD_MB} MB` : `cerca de ${peso(crudo)}`}</strong></div>
        <button class="principal" disabled={!!ocupado} onClick={exportar}>{ocupado === 'exportar' ? 'Exportando…' : listo ? 'Listo, pégalo donde quieras' : 'Exportar y copiar'}</button>
      </aside>
    </main>
  );
}

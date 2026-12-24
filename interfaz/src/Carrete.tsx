import { useEffect, useLayoutEffect, useRef, useState } from 'preact/hooks';
import { api } from './api';
import { EMOCION, Icono, Play, sentidos } from './Iconos';
import { mejorMomento } from './miniaturas';
import type { Clip, Logo } from './tipos';
import { hace, limitar, nombre } from './util';

/** Lo que se ve de cada clip, alrededor de su mejor momento. */
const ANTES = 3.5;
const DESPUES = 2.5;

function Pieza({ clip: c, activa, pausa, mudo, avance, final }: { clip: Clip; activa: boolean; pausa: boolean; mudo: boolean; avance: (v: number) => void; final: () => void }) {
  const video = useRef<HTMLVideoElement>(null);
  const ini = limitar(mejorMomento(c) - ANTES, 0, Math.max(0, c.segundos - ANTES - DESPUES));
  const dura = Math.min(ANTES + DESPUES, c.segundos - ini);
  useEffect(() => {
    const v = video.current!;
    return () => {
      v.removeAttribute('src');
      v.load();
    };
  }, []);
  useEffect(() => {
    const v = video.current!;
    if (!activa || pausa) {
      v.pause();
      // La que sigue espera en su primer cuadro.
      if (!activa && v.readyState) v.currentTime = ini;
      return;
    }
    v.play().catch(() => {});
    let id = 0;
    const paso = () => {
      const va = (v.currentTime - ini) / dura;
      avance(limitar(va, 0, 1));
      if (va >= 1) return final();
      id = requestAnimationFrame(paso);
    };
    id = requestAnimationFrame(paso);
    return () => cancelAnimationFrame(id);
  }, [activa, pausa]);
  return <video ref={video} class={activa ? 'activa' : ''} src={api.video(c.ruta)} preload="auto" muted={mudo || !activa} onLoadedMetadata={(e) => (e.currentTarget.currentTime = ini)} onEnded={() => activa && final()} onError={() => activa && final()} />;
}

/** Las mejores jugadas una detrás de otra, sin crear ningún archivo. El siguiente video espera listo. */
export function Carrete({ clips, logos, cerrar, abrir }: { clips: Clip[]; logos: Record<string, Logo>; cerrar: () => void; abrir: (c: Clip) => void }) {
  const caja = useRef<HTMLDialogElement>(null);
  const barra = useRef<HTMLElement>(null);
  const play = useRef<HTMLButtonElement>(null);
  const [i, setI] = useState(0);
  const [pausa, setPausa] = useState(false);
  const [mudo, setMudo] = useState(false);
  const [acabo, setAcabo] = useState(false);
  const c = clips[i];
  const ultimo = i === clips.length - 1;
  const ir = (n: number) => {
    if (n < 0 || n >= clips.length) return;
    setI(n);
    setPausa(false);
    setAcabo(false);
  };
  // Dos avisos del mismo final no saltan dos clips.
  const sigue = (de: number) => {
    if (de < clips.length - 1) return setI((n) => (n === de ? n + 1 : n));
    setPausa(true);
    setAcabo(true);
  };
  const alternar = () => (acabo ? ir(0) : setPausa(!pausa));

  useLayoutEffect(() => {
    caja.current!.showModal();
    // La barra espaciadora pausa desde el principio.
    play.current!.focus({ focusVisible: false } as FocusOptions);
  }, []);
  useEffect(() => {
    const parar = () => setPausa(true);
    addEventListener('blur', parar);
    return () => removeEventListener('blur', parar);
  }, []);
  const teclas = (e: KeyboardEvent) => {
    const hacer: Record<string, () => void> = {
      ArrowRight: () => ir(i + 1),
      ArrowLeft: () => ir(i - 1),
      m: () => setMudo(!mudo),
      ' ': alternar,
    };
    const h = hacer[e.key.length === 1 ? e.key.toLowerCase() : e.key];
    if (!h || (e.key === ' ' && e.target instanceof HTMLButtonElement)) return;
    e.preventDefault();
    h();
  };
  return (
    <dialog ref={caja} class="carrete" aria-label="Lo mejor, seguido" style={{ '--jc': logos[c.juego]?.color }} onKeyDown={teclas} onClose={cerrar}>
      {clips.slice(i, i + 2).map((x) => (
        <Pieza key={x.ruta} clip={x} activa={x === c} pausa={pausa} mudo={mudo} avance={(v) => barra.current && (barra.current.style.transform = `scaleX(${v})`)} final={() => sigue(clips.indexOf(x))} />
      ))}
      <div class="zona" onClick={alternar} />
      <div class="turnos" aria-hidden="true">{clips.map((x, n) => <i key={x.ruta}>{n < i ? <b class="lleno" /> : n === i && <b key={i} ref={barra} />}</i>)}</div>
      <div class="arriba">
        <span class="meta">{logos[c.juego] && <img src={logos[c.juego].imagen} alt="" />}{c.juego}<i />{hace(c.fecha)}{sentidos(c.momentos).map((e) => <span key={e} class="emoji" title={EMOCION[e][0]}>{EMOCION[e][1]}</span>)}</span>
        <button class="icono" aria-pressed={mudo} aria-label={mudo ? 'Activar el sonido' : 'Silenciar'} title="M" onClick={() => setMudo(!mudo)}><Icono de={mudo ? 'mudo' : 'sonido'} /></button>
        <button class="icono" aria-label="Cerrar" title="Esc" onClick={() => caja.current!.close()}><Icono de="cerrar" /></button>
      </div>
      <div class="abajo">
        <div class="crece" key={c.ruta}><strong>{nombre(c)}</strong><span>{i + 1} de {clips.length}</span></div>
        <button class="borde" onClick={() => abrir(c)}>Abrir clip</button>
        <button class="icono borde" aria-label="Anterior" disabled={!i} onClick={() => ir(i - 1)}><Icono de="atras" /></button>
        <button ref={play} class={acabo ? 'principal' : 'play'} aria-label={acabo ? undefined : pausa ? 'Seguir' : 'Pausar'} title="Espacio" onClick={alternar}>{acabo ? 'Ver de nuevo' : <Play corre={!pausa} />}</button>
        <button class="icono borde" aria-label="Siguiente" disabled={ultimo} onClick={() => ir(i + 1)}><Icono de="adelante" /></button>
      </div>
    </dialog>
  );
}

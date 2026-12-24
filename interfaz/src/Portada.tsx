import { useEffect, useRef, useState } from 'preact/hooks';
import { api } from './api';
import { aparecer, sinMovimiento } from './efectos';
import { Foto, useFoto } from './Foto';
import { EMOCION, Icono, Play, sentidos } from './Iconos';
import { iluminar } from './Luz';
import { mejorMomento } from './miniaturas';
import type { Clip, Logo } from './tipos';
import { hace, limitar, nombre, reloj } from './util';

interface Props {
  clips: Clip[];
  logos: Record<string, Logo>;
  /** Mientras se graba un juego no se reproduce nada por su cuenta. */
  quieto: boolean;
  /** El clip que se está eliminando: su archivo tiene que quedar libre. */
  seVa?: string;
  /** De aquí sale el editor cuando se abre un clip. */
  origen?: string;
  abrir: (c: Clip) => void;
  verLoMejor: () => void;
}

/** Una imagen a todo el ancho que se mueve despacio y, si puede, se convierte en el video. */
function Toma({ clip: c, activa, corre }: { clip: Clip; activa: boolean; corre: boolean }) {
  const caja = useRef<HTMLDivElement>(null);
  const video = useRef<HTMLVideoElement>(null);
  const imagen = useRef<HTMLImageElement>(null);
  const [mira, setMira] = useState(false);
  const [listo, setListo] = useState(false);
  const src = useFoto(c, caja);

  useEffect(() => {
    if (activa && imagen.current) iluminar(imagen.current);
  }, [activa, src]);
  useEffect(() => {
    if (!corre || !src) return;
    // Pasar rápido de una a otra no abre ningún video.
    const r = setTimeout(() => setMira(true), 900);
    return () => {
      clearTimeout(r);
      setMira(false);
    };
  }, [corre, src]);
  useEffect(() => {
    if (!mira) return;
    const v = video.current!;
    v.currentTime = limitar(mejorMomento(c) - 3, 0, c.segundos);
    v.play().catch(() => {});
    return () => {
      setListo(false);
      v.removeAttribute('src');
      v.load();
    };
  }, [mira]);
  return (
    <div ref={caja} class={`toma-p ${activa ? 'activa' : ''}`}>
      {src && <img ref={imagen} src={src} alt="" onLoad={(e) => { aparecer(e.currentTarget); if (activa) iluminar(e.currentTarget); }} />}
      {mira && <video ref={video} class={listo ? 'corre' : ''} src={api.video(c.ruta)} muted loop tabIndex={-1} onPlaying={() => setListo(true)} />}
    </div>
  );
}

/** Lo mejor de la biblioteca, una jugada tras otra. */
export function Portada({ clips, logos, quieto, seVa, origen, abrir, verLoMejor }: Props) {
  const [ruta, setRuta] = useState('');
  const [aLaVista, setALaVista] = useState(true);
  const [conFoco, setConFoco] = useState(() => document.hasFocus());
  const raiz = useRef<HTMLElement>(null);
  const antes = useRef<string>(undefined);
  const i = Math.max(0, clips.findIndex((c) => c.ruta === ruta));
  const c = clips[i];

  const ir = (n: number) => {
    antes.current = c.ruta;
    setRuta(clips[(n + clips.length) % clips.length].ruta);
  };
  useEffect(() => {
    const o = new IntersectionObserver(([e]) => setALaVista(e.isIntersecting), { threshold: 0.25 });
    o.observe(raiz.current!);
    const foco = () => setConFoco(document.hasFocus());
    addEventListener('focus', foco);
    addEventListener('blur', foco);
    return () => {
      o.disconnect();
      removeEventListener('focus', foco);
      removeEventListener('blur', foco);
    };
  }, []);

  const mueve = aLaVista && conFoco;
  const logo = logos[c.juego];
  const tomas = clips.filter((x) => x === c || x.ruta === antes.current);
  return (
    <section ref={raiz} class={`portada ${mueve ? '' : 'pausa'}`} aria-label="Destacados" style={{ '--jc': logo?.color, viewTransitionName: origen === c.ruta ? 'clip' : undefined }}>
      <div class="tomas" onClick={() => abrir(c)}>
        {tomas.map((x) => <Toma key={x.ruta} clip={x} activa={x === c} corre={x === c && mueve && !quieto && !sinMovimiento() && seVa !== x.ruta} />)}
      </div>
      <div class="letras" key={c.ruta}>
        <span class="meta">{logo && <img src={logo.imagen} alt="" />}{c.juego}<i />{hace(c.fecha)}<i />{reloj(c.segundos)}{sentidos(c.momentos).map((e) => <span key={e} class="emoji" title={EMOCION[e][0]}>{EMOCION[e][1]}</span>)}</span>
        <h1>{nombre(c)}</h1>
        <div class="fila">
          <button class="principal" onClick={() => abrir(c)}><Play />Ver clip</button>
          {clips.length > 1 && <button class="borde" onClick={verLoMejor}><Icono de="carrete" lado={18} />Lo mejor, seguido</button>}
        </div>
      </div>
      {clips.length > 1 && (
        <div class="indices">
          {clips.map((x, n) => (
            <button key={x.ruta} aria-pressed={n === i} aria-label={`Destacado ${n + 1}: ${nombre(x)}`} onClick={() => n !== i && ir(n)}>
              <Foto clip={x} />
              {/* La propia animación lleva la cuenta: en pausa, el turno espera. */}
              {n === i && <i key={x.ruta} onAnimationEnd={() => ir(i + 1)} />}
            </button>
          ))}
        </div>
      )}
    </section>
  );
}

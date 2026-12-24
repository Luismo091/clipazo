import { useLayoutEffect, useRef, useState } from 'preact/hooks';
import { api } from './api';
import { quieta, sinMovimiento } from './efectos';
import { decir, EMOCION, Icono, Marca, Play } from './Iconos';
import { Onda } from './Onda';
import type { Clip, Emocion, Momento } from './tipos';
import { deTuVoz, fino, limitar, reloj } from './util';

/** Dónde va el video. Se dibuja directo, sin pasar por el editor: son sesenta cambios por segundo. */
export interface Cabeza {
  t: number;
  pintar: (t: number) => void;
}

interface Props {
  clip: Clip;
  cabeza: Cabeza;
  ini: number;
  fin: number;
  recorte: (ini: number, fin: number) => void;
  corre: boolean;
  busca: boolean;
  reproducir: () => void;
  saltar: (t: number) => void;
  corregir: (t: number, emocion: Emocion | null) => void;
}

/** Dibuja ocho cuadros del clip con un solo video oculto. */
function Tira({ clip }: { clip: Clip }) {
  const ref = useRef<HTMLCanvasElement>(null);
  useLayoutEffect(() => {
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

/** Aparta lo justo las marcas que se taparían, sin cambiarles el orden. */
export function repartir(centros: number[], anchos: number[], total: number) {
  const k = Math.min(1, total / anchos.reduce((a, b) => a + b, 0));
  let suma = 0;
  const previo = anchos.map((a) => (suma += a * k) - (a * k) / 2);
  const grupos: { y: number; n: number }[] = [];
  centros.forEach((c, i) => {
    let g = { y: c - previo[i], n: 1 };
    while (grupos.length && grupos[grupos.length - 1].y > g.y) {
      const a = grupos.pop()!;
      g = { y: (a.y * a.n + g.y * g.n) / (a.n + g.n), n: a.n + g.n };
    }
    grupos.push(g);
  });
  return grupos.flatMap((g) => Array<number>(g.n).fill(limitar(g.y, 0, total - suma))).map((y, i) => y + previo[i]);
}

/** Lo que las marcas pueden salirse por cada lado. */
const BORDE = 18;
/** A esta distancia, en puntos, el recorte se pega a un momento. */
const IMAN = 8;
const pesa = (m: Momento) => m.tipo !== 'juego' || !!m.emocion;

export function Linea({ clip: c, cabeza, ini, fin, recorte, corre, busca, reproducir, saltar, corregir }: Props) {
  const seg = c.segundos;
  const [ancho, setAncho] = useState(800);
  const [tocado, setTocado] = useState<Momento>();
  const pista = useRef<HTMLDivElement>(null);
  const marcas = useRef<HTMLDivElement>(null);
  const aguja = useRef<HTMLDivElement>(null);
  const globo = useRef<HTMLElement>(null);
  const cuenta = useRef<HTMLElement>(null);
  const lugar = useRef<HTMLInputElement>(null);
  const menu = useRef<HTMLDivElement>(null);
  const momentos = c.momentos;

  useLayoutEffect(() => {
    const o = new ResizeObserver(([e]) => setAncho(e.contentRect.width));
    o.observe(pista.current!);
    return () => o.disconnect();
  }, []);

  const brincar = (i: number) => {
    const el = marcas.current?.querySelectorAll('.marca-ico')[i];
    if (el && !quieta() && !sinMovimiento()) el.animate([{}, { transform: 'translateY(-7px) scale(1.5) rotate(-9deg)', offset: 0.3 }, { transform: 'scale(.94) rotate(4deg)', offset: 0.7 }, {}], { duration: 480, easing: 'ease-out' });
  };

  cabeza.pintar = (t) => {
    const antes = cabeza.t;
    cabeza.t = t;
    aguja.current!.style.transform = `translateX(${(t / seg) * 100}%)`;
    // Mover la cabeza sale gratis; cambiar textos y el deslizador obliga a acomodar la página.
    const dice = fino(t);
    if (cuenta.current!.textContent !== dice) {
      cuenta.current!.textContent = globo.current!.textContent = dice;
      lugar.current!.value = String(t);
    }
    // Al pasar por encima, cada emoji da un salto.
    if (t > antes && t - antes < 0.4) momentos.forEach((m, i) => m.t > antes && m.t <= t && brincar(i));
  };
  useLayoutEffect(() => cabeza.pintar(cabeza.t), [seg]);

  /** Lleva un borde del recorte hasta `t`. Cerca de un momento o de la cabeza, se pega. */
  const llevar = (e: HTMLInputElement, cual: 'ini' | 'fin') => {
    let t = +e.value;
    const cerca = [...momentos.filter(pesa).map((m) => m.t), donde.current].filter((x) => Math.abs(x - t) < (IMAN / ancho) * seg);
    if (cerca.length) t = cerca.reduce((a, b) => (Math.abs(b - t) < Math.abs(a - t) ? b : a));
    t = cual === 'ini' ? limitar(t, 0, fin - 1) : limitar(t, ini + 1, seg);
    e.value = String(t);
    const i = momentos.findIndex((m) => pesa(m) && m.t === t);
    if (i >= 0 && t !== (cual === 'ini' ? ini : fin)) brincar(i);
    if (cual === 'ini') recorte(t, fin);
    else recorte(ini, t);
    saltar(t);
  };
  /** Dónde estaba la cabeza al empezar a arrastrar: después va pegada al borde. */
  const donde = useRef(0);
  const borde = (cual: 'ini' | 'fin') => (
    <input class="rec" type="range" aria-label={cual === 'ini' ? 'Inicio del recorte' : 'Final del recorte'} aria-valuetext={fino(cual === 'ini' ? ini : fin)} min={0} max={seg} step={0.01} value={cual === 'ini' ? ini : fin}
      onPointerDown={() => (donde.current = cabeza.t)}
      onInput={(e) => llevar(e.currentTarget, cual)}
      onKeyDown={(e) => {
        const paso = { ArrowLeft: -1, ArrowRight: 1 }[e.key];
        if (!paso) return;
        e.preventDefault();
        const t = (cual === 'ini' ? ini : fin) + paso * (e.shiftKey ? 1 : 0.1);
        const v = cual === 'ini' ? limitar(t, 0, fin - 1) : limitar(t, ini + 1, seg);
        if (cual === 'ini') recorte(v, fin);
        else recorte(ini, v);
        saltar(v);
      }}
    />
  );

  const recortar = () => {
    const t = deTuVoz(c).map((m) => m.t);
    const a = Math.max(0, Math.min(...t) - 3);
    recorte(a, Math.min(seg, Math.max(...t) + 3));
    saltar(a);
  };
  const tocar = (m: Momento) => {
    saltar(Math.max(0, m.t - 1));
    setTocado(m);
    menu.current!.showPopover();
  };
  const elegir = (e: Emocion | null) => {
    menu.current!.hidePopover();
    corregir(tocado!.t, e);
  };

  const pc = (t: number) => `${(t / seg) * 100}%`;
  const salto = [1, 2, 5, 10, 15, 30, 60].find((n) => seg / n <= 7) ?? 120;
  const lugares = repartir(momentos.map((m) => (m.t / seg) * ancho + BORDE), momentos.map((m) => (pesa(m) ? 34 : 20)), ancho + BORDE * 2);
  return (
    <section class="panel linea" aria-label="Línea de tiempo">
      <div class="mandos">
        <span><strong ref={cuenta} /> <span class="sua">de {fino(seg)}</span></span>
        <div class="fila">
          <button class="borde" aria-label="Retroceder 5 segundos" title="Flecha izquierda" onClick={() => saltar(cabeza.t - 5)}>−5 s</button>
          <button class="play" aria-label={corre ? 'Pausar' : 'Reproducir'} title="Espacio" onClick={reproducir}><Play corre={corre} /></button>
          <button class="borde" aria-label="Avanzar 5 segundos" title="Flecha derecha" onClick={() => saltar(cabeza.t + 5)}>+5 s</button>
        </div>
        <div>{momentos.length > 0 && <button class="borde" onClick={recortar}><Icono de="tijera" lado={18} />Recortar jugada</button>}</div>
      </div>
      <div class="pista" ref={pista}>
        <div class="regla">
          {Array.from({ length: Math.floor(seg / salto) + 1 }, (_, i) => <span key={i} aria-hidden="true" style={{ left: pc(i * salto) }}>{reloj(i * salto)}</span>)}
          <input class="pos" ref={lugar} type="range" aria-label="Posición" min={0} max={seg} step={0.01} onInput={(e) => saltar(+e.currentTarget.value)} />
        </div>
        {momentos.length > 0 && (
          <div class="marcas" ref={marcas} role="group" aria-label="Momentos. Flecha arriba y abajo para ir de uno a otro">
            {momentos.map((m, i) => (
              <button key={m.tipo + m.t} class={`e-${m.emocion ?? m.tipo}`} title={`${decir(m)}, ${reloj(m.t)}. Toca para cambiarlo`} aria-label={`${decir(m)} en ${reloj(m.t)}`} aria-haspopup="true" style={{ left: `${lugares[i] - BORDE}px`, '--i': i, anchorName: m === tocado ? '--momento' : undefined } as never} onClick={() => tocar(m)}>
                <Marca tipo={m.tipo} emocion={m.emocion} lado={pesa(m) ? 26 : 18} />
              </button>
            ))}
            {momentos.map((m) => <i key={m.tipo + m.t} class={`e-${m.emocion ?? m.tipo}`} style={{ left: pc(m.t) }} />)}
          </div>
        )}
        {c.onda ? (
          <div class="sonido">
            <Onda de={c.onda} />
            {deTuVoz(c).map((m) => <i key={m.tipo + m.t} class={`e-${m.emocion ?? m.tipo}`} style={{ left: pc(Math.max(0, m.t - 0.6)), width: pc(2.2), '--f': m.fuerza }} />)}
          </div>
        ) : busca && <div class="sonido busca"><span>Buscando tus reacciones…</span></div>}
        <div class="tira">
          <Tira clip={c} />
          <div class="fuera" style={{ left: 0, width: pc(ini) }} />
          <div class="fuera" style={{ right: 0, left: pc(fin) }} />
          <div class="dentro" style={{ left: pc(ini), width: pc(fin - ini) }} />
          {borde('ini')}
          {borde('fin')}
        </div>
        <div class="cabeza" ref={aguja}><b ref={globo} /></div>
      </div>
      <div ref={menu} popover="auto" class="menu sentir" role="group" aria-label="¿Qué pasó aquí?" style={{ positionAnchor: '--momento' } as never}>
        <span>¿Qué pasó aquí?</span>
        <div>{(Object.keys(EMOCION) as Emocion[]).map((e) => <button key={e} aria-pressed={tocado?.emocion === e} aria-label={EMOCION[e][0]} onClick={() => elegir(e)}><Marca tipo="voz" emocion={e} lado={28} /><small>{EMOCION[e][0]}</small></button>)}</div>
        <button class="malo" onClick={() => elegir(null)}><Icono de="borrar" lado={18} />Quitar de la línea</button>
      </div>
    </section>
  );
}

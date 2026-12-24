import { useEffect, useRef, useState } from 'preact/hooks';
import { api } from './api';
import { Fijar } from './Iconos';
import type { Ajustes, Clip, Estado } from './tipos';
import { dia, hora, nombre, peso, reloj, tiempo } from './util';

interface Props {
  clips?: Clip[];
  estado?: Estado;
  ajustes: Ajustes;
  cambiar: (a: Ajustes) => void;
  guardar: (segundos: number) => void;
  abrir: (c: Clip) => void;
  editarClip: (ruta: string, cambio: { fijado: boolean }) => void;
}

function Cinta({ estado, ajustes, cambiar, guardar }: Pick<Props, 'estado' | 'ajustes' | 'cambiar' | 'guardar'>) {
  const { memoria, clip: largo, encendida } = ajustes.captura;
  const captura = (c: Partial<Ajustes['captura']>) => cambiar({ ...ajustes, captura: { ...ajustes.captura, ...c } });
  const barras = estado?.barras ?? Array<number>(80).fill(0);
  const pie = !encendida ? 'La grabación está apagada' : !estado?.juego ? 'Abre un juego y empieza a llenarse sola' : 'Arrastra para elegir desde dónde guardar';
  return (
    <section class="panel cinta" aria-label="Cinta de repetición">
      <div class="izq col">
        <div class="barras">
          <input type="range" aria-label="Segundos hacia atrás que se guardan" aria-valuetext={tiempo(largo)} min={5} max={memoria} step={5} value={largo} onInput={(e) => captura({ clip: +e.currentTarget.value })} />
          <div>{barras.map((b, i) => <i key={i} class={(barras.length - i) * memoria / barras.length <= largo + 0.01 && encendida ? 'on' : ''} style={{ height: `${Math.max(5, b * 100)}%` }} />)}</div>
          <b style={{ right: `calc(${(largo / memoria) * 100}% - 2px)` }} />
        </div>
        <div class="pie"><span>hace {tiempo(memoria)}</span><span>{pie}</span><span>ahora</span></div>
      </div>
      <div class="der col">
        {encendida ? (
          <button class="principal guardar" onClick={() => guardar(largo)}>Guardar {tiempo(largo)}<kbd>{ajustes.atajos.guardar}</kbd></button>
        ) : (
          <button class="principal guardar" onClick={() => captura({ encendida: true })}>Encender</button>
        )}
        <div class="largos">
          {[15, 30, 60, 120].filter((n) => n <= memoria).map((n) => <button key={n} class="borde" aria-pressed={largo === n} onClick={() => captura({ clip: n })}>{tiempo(n)}</button>)}
        </div>
      </div>
    </section>
  );
}

/** El video se carga solo cuando la tarjeta se acerca a la pantalla. */
function Miniatura({ clip }: { clip: Clip }) {
  const ref = useRef<HTMLVideoElement>(null);
  const [cerca, setCerca] = useState(false);
  useEffect(() => {
    const o = new IntersectionObserver(([e]) => setCerca(e.isIntersecting), { rootMargin: '200px' });
    o.observe(ref.current!);
    return () => o.disconnect();
  }, []);
  const mejor = clip.momentos.reduce((a, m) => (m.fuerza > a.fuerza ? m : a), { t: clip.segundos / 2, fuerza: -1 });
  return <video ref={ref} muted preload="metadata" tabIndex={-1} src={cerca ? `${api.video(clip.ruta)}#t=${mejor.t.toFixed(1)}` : undefined} />;
}

export function Biblioteca(p: Props) {
  const [filtro, setFiltro] = useState('');
  const [busca, setBusca] = useState('');
  const clips = p.clips ?? [];
  const juegos = [...new Set(clips.map((c) => c.juego))].sort();
  const q = busca.trim().toLowerCase();
  const ver = clips.filter((c) => (!filtro || (filtro === '*' ? c.fijado : c.juego === filtro)) && `${nombre(c)} ${c.juego}`.toLowerCase().includes(q));
  const grupos = new Map<string, Clip[]>();
  for (const c of ver) grupos.set(dia(c.fecha), [...(grupos.get(dia(c.fecha)) ?? []), c]);
  const boton = (id: string, texto: string) => <button key={id} class="borde" aria-pressed={filtro === id} onClick={() => setFiltro(id)}>{texto}</button>;

  return (
    <>
      <Cinta {...p} />
      <main class="biblioteca">
        <div class="fila filtros">
          <h1>Tus clips</h1>
          {boton('', 'Todos')}
          {boton('*', 'Fijados')}
          {juegos.map((j) => boton(j, j))}
          <label>Buscar<input type="search" value={busca} onInput={(e) => setBusca(e.currentTarget.value)} /></label>
        </div>
        {p.clips && !ver.length && (
          <p class="vacio sua">
            {clips.length ? 'Ningún clip coincide. Cambia el filtro o la búsqueda.' : `Aquí van a aparecer tus clips. Abre VALORANT, Fortnite u otro juego y presiona ${p.ajustes.atajos.guardar} cuando pase algo bueno.`}
          </p>
        )}
        {[...grupos].map(([d, l]) => (
          <section key={d}>
            <div class="dia"><h2>{d}</h2><span class="sua">{l.length} {l.length === 1 ? 'clip' : 'clips'}, {peso(l.reduce((a, c) => a + c.bytes, 0) / 1e6)}</span></div>
            <div class="rejilla">
              {l.map((c) => (
                <article key={c.ruta} class="panel carta">
                  <button class="mini" aria-label={`Editar ${nombre(c)}`} onClick={() => p.abrir(c)}><Miniatura clip={c} /><span>{reloj(c.segundos)}</span></button>
                  <div class="datos">
                    <div class="crece"><strong class="corta" style={{ display: 'block' }}>{nombre(c)}</strong><div class="sua corta" style={{ fontSize: 14 }}>{c.juego}, {hora(c.fecha)}{c.automatico && ', automático'}</div></div>
                    <button class="icono" aria-pressed={c.fijado} aria-label={`${c.fijado ? 'Quitar de fijados' : 'Fijar'}: ${nombre(c)}`} onClick={() => p.editarClip(c.ruta, { fijado: !c.fijado })}><Fijar on={c.fijado} /></button>
                  </div>
                </article>
              ))}
            </div>
          </section>
        ))}
      </main>
    </>
  );
}

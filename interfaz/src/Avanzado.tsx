import { useEffect, useState } from 'preact/hooks';
import { api } from './api';
import type { Ajustes, Estado, Grafica, Medida } from './tipos';
import { limitar, num } from './util';

interface Props {
  captura: Ajustes['captura'];
  estado?: Estado;
  cambiar: (c: Partial<Ajustes['captura']>) => void;
}

const limpio = (g: string) => g.replace(/\((TM|R)\)/g, '');

/** Cuánto le sobra a una gráfica para lo que se le pide. */
function juicio(m: Medida, fps: number) {
  if (!m.fps) return 'No puede con estos ajustes';
  const veces = m.fps / fps;
  return veces < 1 ? 'No alcanza' : veces < 1.5 ? 'Va justa' : `${num(veces, veces < 10 ? 1 : 0)} veces lo que pides`;
}

/** Quién comprime el video. */
export function Avanzado({ captura: c, estado, cambiar }: Props) {
  const [lista, setLista] = useState<Grafica[]>([]);
  const [medidas, setMedidas] = useState<Medida[]>();
  const [mide, setMide] = useState(false);
  const [error, setError] = useState('');
  useEffect(() => void api.graficas().then(setLista).catch((e) => setError(String(e))), []);
  // Lo medido solo vale para la resolución y los cuadros con que se midió.
  useEffect(() => setMedidas(undefined), [c.alto, c.fps, c.mbps]);

  const comparar = async () => {
    setError('');
    setMide(true);
    try {
      setMedidas(await api.compararGraficas());
    } catch (e) {
      setError(String(e));
    }
    setMide(false);
  };
  const tope = Math.max(1, ...(medidas ?? []).map((m) => m.fps));
  const nota = (g: Grafica) =>
    g.id === 'procesador'
      ? 'Deja libres las gráficas, pero gasta mucho más procesador.'
      : g.pantalla
        ? 'Dibuja tu pantalla: la imagen no sale de ella.'
        : 'No dibuja tu pantalla: cada cuadro tiene que viajar hasta ella.';
  const opciones: Grafica[] = [{ id: 'auto', nombre: 'Automático', pantalla: false }, ...lista];
  return (
    <>
      <div class="col" style={{ gap: 4 }}>
        <strong>Quién comprime el video</strong>
        <span class="sua">{estado?.juego && estado.codificador ? `Ahora mismo graba con ${limpio(estado.codificador)}. Si cambias, la cinta empieza de nuevo.` : 'Si la que elijas no puede, Clipazo usa otra y te avisa.'}</span>
      </div>
      <div class={`graficas ${mide ? 'mide' : ''}`} role="group" aria-label="Quién comprime el video">
        {opciones.map((g) => {
          const m = medidas?.find((x) => x.id === g.id);
          return (
            <button key={g.id} class="borde" aria-pressed={c.grafica === g.id} onClick={() => cambiar({ grafica: g.id })}>
              <i class="punto" />
              <span class="crece">
                <span class="fila"><strong>{limpio(g.nombre)}</strong>{g.id === 'auto' && <span class="sello">Recomendado</span>}</span>
                <span class="sua">{g.id === 'auto' ? 'Usa la que dibuja tu pantalla y, si se queda corta, pasa a otra.' : nota(g)}</span>
                {m && <span class="rinde"><i style={{ '--v': limitar(m.fps / tope, 0, 1) }} /></span>}
              </span>
              {m && <span class="medida"><b>{m.fps ? `${num(m.fps)} fps` : 'Sin dato'}</b><span class="sua">{juicio(m, c.fps)}</span></span>}
            </button>
          );
        })}
      </div>
      <div class="opcion">
        <div><strong>Comparar en este equipo</strong><span class="sua">{error || (estado?.juego ? 'Cierra el juego primero: la prueba usa toda la gráfica unos segundos.' : `Mide cuántos cuadros comprime cada una a ${c.alto}p. Tarda unos segundos.`)}</span></div>
        <button class={`borde ${mide ? 'trabaja' : ''}`} disabled={mide || !!estado?.juego} onClick={() => void comparar()}>{mide ? 'Midiendo…' : medidas ? 'Medir otra vez' : 'Comparar'}</button>
      </div>
    </>
  );
}

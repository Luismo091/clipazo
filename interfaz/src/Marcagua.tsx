import { Casilla } from './AjustesVista';
import { Rango } from './Controles';
import type { Ajustes, Clip, Esquina, Formato } from './tipos';
import { num } from './util';

type Marca = Ajustes['marca'];

const ESQUINAS: [Esquina, string][] = [
  ['arriba-izquierda', 'Arriba a la izquierda'],
  ['arriba-derecha', 'Arriba a la derecha'],
  ['abajo-izquierda', 'Abajo a la izquierda'],
  ['abajo-derecha', 'Abajo a la derecha'],
];

/** Un edit entero ya la trae en la imagen; si se le recortan los lados, la pierde. */
export const yaMarcado = (c: Clip, f: Formato) => !!c.marcado && (f === 'completo' || c.ancho / c.alto === (f === 'vertical' ? 9 / 16 : 1));

/** La marca de agua sobre un recuadro con la forma del video. Imita la que dibuja `nucleo/src/marca.rs`. */
export function Marcagua({ de }: { de: Marca }) {
  const nombre = de.texto.trim() || 'Clipazo';
  return (
    <div class={`marcagua ${de.lugar}`} style={{ '--f': de.fuerza, '--n': [...nombre].length }} aria-hidden="true">
      <span><svg viewBox="0 0 30 30"><path fill-rule="evenodd" d="M7.5 0H22.5A7.5 7.5 0 0 1 30 7.5V22.5A7.5 7.5 0 0 1 22.5 30H7.5A7.5 7.5 0 0 1 0 22.5V7.5A7.5 7.5 0 0 1 7.5 0ZM14 9L6.5 15L14 21ZM23 9L15.5 15L23 21Z" /></svg>{nombre}</span>
    </div>
  );
}

export function AjustesMarca({ marca: m, poner }: { marca: Marca; poner: (m: Marca) => void }) {
  const cambiar = (c: Partial<Marca>) => poner({ ...m, ...c });
  return (
    <div class="panel caja col marca-caja">
      <Casilla on={m.activa} poner={(activa) => cambiar({ activa })} titulo="Marca de agua" nota="Tu nick y el logo en una esquina al exportar, en Discord, en Vertical y en los edits automáticos. “Copiar” entrega el original sin tocar: no la lleva." />
      {m.activa && (
        <>
          <div class={`vitrina ${m.lugar}`}><Marcagua de={m} /></div>
          <span class="sua nota">Así queda en la esquina de un video de 1080p. En vertical se aparta de los botones de TikTok y Reels.</span>
          <div class="marca-campos">
            <label class="col" style={{ gap: 6 }}><strong>Tu nick</strong><input type="text" maxLength={24} placeholder="Vacío dice Clipazo" value={m.texto} onInput={(e) => cambiar({ texto: e.currentTarget.value })} /></label>
            <div class="col" style={{ gap: 6 }}>
              <strong>Esquina</strong>
              <div class="esquinas" role="group" aria-label="Esquina">
                {ESQUINAS.map(([id, t]) => <button key={id} class={`borde ${id}`} aria-label={t} title={t} aria-pressed={m.lugar === id} onClick={() => cambiar({ lugar: id })}><i /></button>)}
              </div>
            </div>
            <label class="col" style={{ gap: 6 }}><strong>Fuerza: {num(m.fuerza * 100)} %</strong><Rango min={0.2} max={1} step={0.05} value={m.fuerza} onInput={(e) => cambiar({ fuerza: +e.currentTarget.value })} /></label>
          </div>
        </>
      )}
    </div>
  );
}

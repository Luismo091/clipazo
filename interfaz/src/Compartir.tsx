import { useId } from 'preact/hooks';
import { Icono, Visto } from './Iconos';
import type { Clip } from './tipos';
import { nombre } from './util';

export type Que = 'copiar' | 'discord' | 'vertical';
/** Lo que se está preparando o acaba de quedar listo. */
export interface Tarea { ruta: string; que: Que; lista: boolean }

export const COMPARTIR: Record<Que, [string, string]> = {
  copiar: ['Copiar', 'Copiando…'],
  discord: ['Discord', 'Preparando…'],
  vertical: ['Vertical', 'Preparando…'],
};

interface Props {
  clip: Clip;
  tarea?: Tarea;
  compartir: (c: Clip, que: Que) => void;
  mostrar: (c: Clip) => void;
  borrar: (c: Clip) => void;
}

export function BotonCompartir({ clip, que, tarea, compartir, clase, children }: Pick<Props, 'clip' | 'tarea' | 'compartir'> & { que: Que; clase: string; children?: string }) {
  const mia = tarea?.ruta === clip.ruta && tarea.que === que ? tarea : undefined;
  const [texto, espera] = COMPARTIR[que];
  return (
    <button class={`${clase} ${mia ? (mia.lista ? 'listo' : 'trabaja') : ''}`} aria-label={`${texto}: ${nombre(clip)}`} disabled={!!tarea && !tarea.lista} onClick={() => compartir(clip, que)}>
      {mia?.lista ? <Visto /> : <Icono de={que} lado={18} />}
      {mia ? (mia.lista ? 'Listo' : espera) : (children ?? texto)}
    </button>
  );
}

/** Lo que se hace con un clip sin abrirlo. */
export function Acciones(p: Props) {
  const id = useId();
  const { clip } = p;
  const ocupado = !!p.tarea && !p.tarea.lista;
  const cerrar = (hacer: () => void) => () => {
    document.getElementById(id)?.hidePopover();
    hacer();
  };
  return (
    <div class={`acciones ${p.tarea?.ruta === clip.ruta ? 'activa' : ''}`}>
      <BotonCompartir {...p} que="copiar" clase="accion" />
      <BotonCompartir {...p} que="discord" clase="accion" />
      <button class="accion mas" aria-label={`Más opciones: ${nombre(clip)}`} popovertarget={id} style={{ anchorName: `--${id}` } as never}><Icono de="mas" lado={18} /></button>
      <div id={id} popover="auto" class="menu" style={{ positionAnchor: `--${id}` } as never}>
        <button disabled={ocupado} onClick={cerrar(() => p.compartir(clip, 'vertical'))}><Icono de="vertical" lado={18} />Vertical para TikTok y Reels</button>
        <button onClick={cerrar(() => p.mostrar(clip))}><Icono de="carpeta" lado={18} />Mostrar en carpeta</button>
        <button class="malo" onClick={cerrar(() => p.borrar(clip))}><Icono de="borrar" lado={18} />Eliminar</button>
      </div>
    </div>
  );
}

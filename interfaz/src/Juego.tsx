import { useLayoutEffect, useRef } from 'preact/hooks';
import { llegar } from './efectos';
import { Icono } from './Iconos';
import type { Estado, Logo } from './tipos';
import { corto, duracion } from './util';

interface Props {
  estado?: Estado;
  encendida: boolean;
  logo?: Logo;
  /** Sube cada vez que un clip queda guardado. */
  guardados: number;
}

/** El juego que se está grabando, con su logo y su color. */
export function Juego({ estado, encendida, logo, guardados }: Props) {
  const juego = encendida ? estado?.juego : null;
  const marco = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => llegar(marco.current!), [juego]);
  return (
    <div class={`juego ${juego ? 'viva' : ''}`}>
      <i class="halo" />
      <div class="marco" ref={marco} key={juego ?? ''}>
        <i class="gira" />
        <i class="fondo"><i /></i>
        {guardados > 0 && <i key={guardados} class="destello" />}
        <span class="logo">{logo && juego ? <img src={logo.imagen} alt="" /> : juego ? <b>{juego[0]}</b> : <Icono de="mando" lado={38} />}</span>
        <span class="datos">
          {juego && estado ? (
            <>
              <span class="rec"><i />{duracion(estado.desde)}</span>
              <strong>{juego}</strong>
              {estado.alto > 0 && <span class="sua">{estado.alto}p a {estado.fps} fps</span>}
              {estado.codificador && <span class="sua corta" title={estado.codificador}>{corto(estado.codificador)}</span>}
            </>
          ) : (
            <>
              <strong>{encendida ? 'Abre un juego' : 'En pausa'}</strong>
              <span class="sua">{encendida ? 'Clipazo lo reconoce y graba solo.' : 'No se graba nada.'}</span>
            </>
          )}
        </span>
      </div>
    </div>
  );
}

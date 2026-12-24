import { useEffect, useState } from 'preact/hooks';
import { api } from './api';
import { Casilla } from './AjustesVista';
import { Icono } from './Iconos';
import type { Ajustes, Estado, Programa } from './tipos';

interface Props {
  captura: Ajustes['captura'];
  estado?: Estado;
  cambiar: (c: Partial<Ajustes['captura']>) => void;
}

export function JuegosVista({ captura: c, estado, cambiar }: Props) {
  const [abiertos, setAbiertos] = useState<Programa[]>();
  const listas = [c.juegos, c.ignorados, c.detectar];
  useEffect(() => {
    let vivo = true;
    const ver = () => api.programas().then((p) => vivo && setAbiertos(p)).catch(() => vivo && setAbiertos([]));
    // El motor aplica los ajustes un instante después.
    const r = setTimeout(ver, 500);
    if (!abiertos) void ver();
    addEventListener('focus', ver);
    return () => {
      vivo = false;
      clearTimeout(r);
      removeEventListener('focus', ver);
    };
  }, listas);

  const igual = (a: string) => (b: string) => a.toLowerCase() === b.toLowerCase();
  const sin = (l: string[], exe: string) => l.filter((x) => !igual(exe)(x));
  const agregar = (exe: string) => cambiar({ juegos: [...sin(c.juegos, exe), exe], ignorados: sin(c.ignorados, exe) });
  const ignorar = (exe: string) => cambiar({ ignorados: [...sin(c.ignorados, exe), exe], juegos: sin(c.juegos, exe) });
  const lista = (titulo: string, exes: string[], quitar: (exe: string) => void) =>
    exes.length > 0 && (
      <div class="col">
        <strong>{titulo}</strong>
        <div class="fila">{exes.map((e) => <span key={e} class="ficha">{e}<button aria-label={`Quitar ${e}`} onClick={() => quitar(e)}><Icono de="cerrar" lado={16} /></button></span>)}</div>
      </div>
    );

  return (
    <>
      <div class="panel caja"><Casilla on={c.detectar} poner={(detectar) => cambiar({ detectar })} titulo="Detectar juegos automáticamente" nota="Reconoce los de Steam, Epic, Riot, Xbox y los que Windows ya sabe que son juegos. Los lanzadores no cuentan." /></div>
      {estado?.juego && estado.exe && (
        <div class="opcion panel caja">
          <div><strong>Grabando {estado.juego}</strong><span class="sua">{estado.exe}</span></div>
          <button class="borde" onClick={() => ignorar(estado.exe!)}>No es un juego</button>
        </div>
      )}
      <div class="col">
        <strong>Abiertos ahora</strong>
        <span class="sua">Si un juego no se reconoce solo, agrégalo aquí una vez.</span>
        <ul class="programas">
          {abiertos?.map((p) => (
            <li key={p.exe}>
              <span class="crece corta"><strong>{p.juego ?? p.titulo}</strong><span class="sua corta">{p.exe}</span></span>
              {p.juego ? <span class="es">Se graba solo</span> : <button class="borde" onClick={() => agregar(p.exe)}>Agregar</button>}
            </li>
          ))}
          {abiertos?.length === 0 && <li class="sua">No hay otros programas con ventana abierta.</li>}
        </ul>
      </div>
      {lista('Agregados por ti', c.juegos, (e) => cambiar({ juegos: sin(c.juegos, e) }))}
      {lista('Nunca se graban', c.ignorados, (e) => cambiar({ ignorados: sin(c.ignorados, e) }))}
    </>
  );
}

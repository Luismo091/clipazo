import { useCallback, useEffect, useRef, useState } from 'preact/hooks';
import { api } from './api';
import { AjustesVista } from './AjustesVista';
import { Biblioteca } from './Biblioteca';
import { Editor } from './Editor';
import type { Ajustes, Clip, Estado } from './tipos';
import { nombre, num } from './util';

type Vista = 'biblioteca' | 'editor' | 'ajustes';
type Aviso = { texto: string; malo?: boolean; boton?: string; accion?: () => void };

export function App() {
  const [vista, setVista] = useState<Vista>('biblioteca');
  const [ajustes, setAjustes] = useState<Ajustes>();
  const [carpeta, setCarpeta] = useState('');
  const [clips, setClips] = useState<Clip[]>();
  const [abierto, setAbierto] = useState<string>();
  const [estado, setEstado] = useState<Estado>();
  const [aviso, setAviso] = useState<Aviso>();
  const espera = useRef<number>(undefined);
  const cierre = useRef<number>(undefined);

  const avisar = useCallback((a: Aviso) => {
    clearTimeout(cierre.current);
    setAviso(a);
    // Los problemas se quedan hasta que alguien los cierre.
    if (!a.malo) cierre.current = window.setTimeout(() => setAviso(undefined), 10_000);
  }, []);
  const fallo = useCallback((e: unknown) => avisar({ texto: String(e), malo: true }), [avisar]);
  const cargar = useCallback(() => api.clips().then(setClips).catch(fallo), [fallo]);

  useEffect(() => {
    api
      .inicio()
      .then((i) => {
        setAjustes(i.ajustes);
        setCarpeta(i.carpeta);
        if (i.aviso) avisar({ texto: i.aviso, malo: true });
      })
      .catch(fallo);
    void cargar();
    return api.escuchar((e) => {
      if (e.tipo === 'error') fallo(e.dato);
      if (e.tipo === 'edit') avisar({ texto: 'Hay un edit nuevo en tu biblioteca.' });
      if (e.tipo === 'clip') {
        const { automatico, segundos, tardo_ms } = e.dato;
        avisar({ texto: `${automatico ? 'Jugada guardada' : 'Clip guardado'}: ${num(segundos)} s en ${tardo_ms} ms.` });
      }
      if (e.tipo === 'clip' || e.tipo === 'edit') void cargar();
    });
  }, []);

  useEffect(() => {
    const ver = () => {
      if (!document.hidden) api.estado().then(setEstado).catch(() => {});
    };
    ver();
    const r = setInterval(ver, vista === 'biblioteca' ? 1000 : 4000);
    document.addEventListener('visibilitychange', ver);
    return () => {
      clearInterval(r);
      document.removeEventListener('visibilitychange', ver);
    };
  }, [vista]);

  if (!ajustes) {
    return <div class="app" data-tema="grafito" data-acento="brasa">{aviso && <p style={{ padding: 28 }}>{aviso.texto}</p>}</div>;
  }

  const cambiar = (a: Ajustes) => {
    setAjustes(a);
    // Al arrastrar un control solo se aplica el último valor.
    clearTimeout(espera.current);
    espera.current = window.setTimeout(() => api.cambiarAjustes(a).catch(fallo), 400);
  };
  const editarClip = (ruta: string, cambio: { titulo?: string; fijado?: boolean }) => {
    setClips((l) => l?.map((c) => (c.ruta === ruta ? { ...c, ...cambio } : c)));
    api.cambiarClip(ruta, cambio).catch((e) => {
      fallo(e);
      void cargar();
    });
  };
  const borrar = async (c: Clip) => {
    setVista('biblioteca');
    setAbierto(undefined);
    try {
      // Windows no deja mover un video que todavía se está mostrando.
      await new Promise((r) => setTimeout(r, 150));
      await api.tirar(c.ruta);
      avisar({
        texto: `Eliminaste “${nombre(c)}”.`,
        boton: 'Deshacer',
        accion: () => {
          setAviso(undefined);
          api.recuperar(c.ruta).then(cargar).catch(fallo);
        },
      });
    } catch (e) {
      fallo(e);
    }
    void cargar();
  };

  const clip = clips?.find((c) => c.ruta === abierto) ?? clips?.[0];
  const encendida = ajustes.captura.encendida;
  const pestana = (id: Vista, texto: string, apagada = false) => (
    <button aria-pressed={vista === id} disabled={apagada} onClick={() => setVista(id)}>{texto}</button>
  );

  return (
    <div class="app" data-tema={ajustes.apariencia.tema} data-acento={ajustes.apariencia.acento}>
      <header>
        <div class="marca">
          <svg width="30" height="22" viewBox="0 0 30 22" aria-hidden="true">
            <rect width="30" height="22" rx="4" fill="var(--ac)" />
            <path d="M14 5L7 11L14 17ZM23 5L16 11L23 17Z" fill="var(--tin)" />
          </svg>
          Clipazo
        </div>
        <nav aria-label="Secciones" class="pestanas">
          {pestana('biblioteca', 'Biblioteca')}
          {pestana('editor', 'Editor', !clip)}
          {pestana('ajustes', 'Ajustes')}
        </nav>
        <span class="ahora sua">
          {!encendida ? 'Grabación apagada' : estado?.juego ? <>Grabando <strong style={{ color: 'var(--txt)' }}>{estado.juego}</strong></> : 'Esperando un juego'}
        </span>
      </header>

      {estado?.aviso && <div class="aviso malo fila"><span class="crece">{estado.aviso}.</span></div>}
      {aviso && (
        <div class={`aviso fila ${aviso.malo ? 'malo' : ''}`} role={aviso.malo ? 'alert' : 'status'}>
          <span class="crece" style={{ userSelect: 'text', overflowWrap: 'anywhere' }}>{aviso.texto}</span>
          {aviso.boton && <button class="fuerte" onClick={aviso.accion}>{aviso.boton}</button>}
          <button onClick={() => setAviso(undefined)}>Cerrar</button>
        </div>
      )}

      {vista === 'biblioteca' && (
        <Biblioteca
          clips={clips}
          estado={estado}
          ajustes={ajustes}
          cambiar={cambiar}
          guardar={(s) => void api.guardar(s).catch(fallo)}
          abrir={(c) => {
            setAbierto(c.ruta);
            setVista('editor');
          }}
          editarClip={editarClip}
        />
      )}
      {vista === 'editor' && clip && (
        <Editor
          key={clip.ruta}
          clip={clip}
          volver={() => setVista('biblioteca')}
          editarClip={editarClip}
          borrar={() => void borrar(clip)}
          fallo={fallo}
          abrirEdit={async (ruta) => {
            await cargar();
            setAbierto(ruta);
          }}
        />
      )}
      {vista === 'ajustes' && (
        <AjustesVista ajustes={ajustes} cambiar={cambiar} clips={clips ?? []} carpeta={carpeta} abrirCarpeta={() => void api.abrirCarpeta().catch(fallo)} />
      )}
    </div>
  );
}

import { useCallback, useEffect, useRef, useState } from 'preact/hooks';
import { api } from './api';
import { AjustesVista } from './AjustesVista';
import { Biblioteca } from './Biblioteca';
import type { Que, Tarea } from './Compartir';
import { alInstante, conTransicion } from './efectos';
import { Editor } from './Editor';
import { Icono } from './Iconos';
import { Luz } from './Luz';
import type { Ajustes, Clip, Estado } from './tipos';
import { nombre, num, peso, tiempo } from './util';

type Vista = 'biblioteca' | 'editor' | 'ajustes';
type Aviso = { texto: string; malo?: boolean; botones?: [string, () => void][] };

export function App() {
  const [vista, setVista] = useState<Vista>('biblioteca');
  const [ajustes, setAjustes] = useState<Ajustes>();
  const [inicio, setInicio] = useState<Awaited<ReturnType<typeof api.inicio>>>();
  const [tarea, setTarea] = useState<Tarea>();
  const [clips, setClips] = useState<Clip[]>();
  const [abierto, setAbierto] = useState<string>();
  const [estado, setEstado] = useState<Estado>();
  const [aviso, setAviso] = useState<Aviso>();
  const [guardados, setGuardados] = useState(0);
  // Los avisos llegan por fuera de Preact y necesitan los ajustes del momento.
  const vigentes = useRef<Ajustes>(undefined);
  vigentes.current = ajustes;
  const espera = useRef<number>(undefined);
  const cierre = useRef<number>(undefined);

  const avisar = useCallback((a: Aviso) => {
    clearTimeout(cierre.current);
    setAviso(a);
    // Los problemas se quedan hasta que alguien los cierre.
    if (!a.malo) cierre.current = window.setTimeout(() => setAviso(undefined), 8000);
  }, []);
  const fallo = useCallback((e: unknown) => avisar({ texto: String(e), malo: true }), [avisar]);
  const cargar = useCallback(() => api.clips().then(setClips).catch(fallo), [fallo]);

  const abrir = (ruta: string) => {
    setAviso(undefined);
    alInstante(() => setAbierto(ruta));
    conTransicion(() => setVista('editor'));
  };
  const compartir = async (c: Pick<Clip, 'ruta' | 'segundos' | 'bytes'>, que: Que) => {
    const limite = vigentes.current?.compartir.discord_mb ?? 20;
    const mostrar = (ruta: string): [string, () => void] => ['Mostrar en carpeta', () => void api.mostrarArchivo(ruta).catch(fallo)];
    const mb = c.bytes / 1e6;
    const cabe = mb < limite * 0.95;
    setTarea({ ruta: c.ruta, que, lista: false });
    try {
      if (que === 'copiar' || (que === 'discord' && cabe)) {
        await api.copiar(c.ruta);
        const pesa = que === 'copiar' && !cabe;
        avisar({ texto: pesa ? `Copiado: pesa ${peso(mb)}. Discord admite ${limite} MB.` : 'Copiado. Pégalo con Ctrl+V.', botones: pesa ? [['Hacerlo liviano', () => void compartir(c, 'discord')]] : undefined });
      } else {
        const forma = que === 'vertical' ? 'vertical' : 'completo';
        const r = await api.exportar(c.ruta, { ini: 0, fin: c.segundos, formato: forma, texto: '', equipo: 1, microfono: 1, max_mb: que === 'discord' ? limite : null });
        avisar({ texto: que === 'discord' ? `Copiado y con menos de ${limite} MB. Pégalo con Ctrl+V.` : 'Versión vertical copiada. Pégala con Ctrl+V.', botones: [mostrar(r)] });
      }
      setTarea({ ruta: c.ruta, que, lista: true });
      setTimeout(() => setTarea((t) => (t?.lista ? undefined : t)), 1800);
    } catch (e) {
      setTarea(undefined);
      fallo(e);
    }
  };
  const volver = () => (vista === 'editor' ? conTransicion(() => setVista('biblioteca')) : setVista('biblioteca'));

  useEffect(() => {
    api
      .inicio()
      .then((i) => {
        setAjustes(i.ajustes);
        setInicio(i);
        if (i.aviso) avisar({ texto: i.aviso, malo: true });
      })
      .catch(fallo);
    void cargar();
    return api.escuchar((e) => {
      if (e.tipo === 'error') fallo(e.dato);
      if (e.tipo === 'edit') avisar({ texto: 'Hay un edit nuevo en tu biblioteca.' });
      if (e.tipo === 'clip') {
        const { automatico, segundos, tardo_ms, ruta, bytes, copiado } = e.dato;
        setGuardados((n) => n + 1);
        avisar({ texto: `${automatico ? 'Jugada guardada' : 'Clip guardado'}: ${tiempo(Math.round(segundos))} en ${num(tardo_ms)} ms.${copiado ? ' Ya está en el portapapeles.' : ''}`, botones: [['Para Discord', () => void compartir({ ruta, segundos, bytes }, 'discord')], ['Abrir', () => abrir(ruta)]] });
      }
      if (e.tipo === 'clip' || e.tipo === 'edit') void cargar();
    });
  }, []);

  useEffect(() => {
    const ver = () => {
      if (!document.hidden) api.estado().then(setEstado).catch(() => {});
    };
    let r = 0;
    // Con la ventana atrás, mientras juegas, se pregunta mucho menos.
    const ritmo = () => {
      clearInterval(r);
      r = window.setInterval(ver, vista === 'editor' || !document.hasFocus() ? 5000 : 1000);
    };
    ver();
    ritmo();
    addEventListener('focus', ritmo);
    addEventListener('blur', ritmo);
    document.addEventListener('visibilitychange', ver);
    return () => {
      clearInterval(r);
      removeEventListener('focus', ritmo);
      removeEventListener('blur', ritmo);
      document.removeEventListener('visibilitychange', ver);
    };
  }, [vista]);

  if (!ajustes) {
    return <div class="app" data-tema="negro" data-acento="brasa">{aviso && <p style={{ padding: 28 }}>{aviso.texto}</p>}</div>;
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
        botones: [['Deshacer', () => {
          setAviso(undefined);
          api.recuperar(c.ruta).then(cargar).catch(fallo);
        }]],
      });
    } catch (e) {
      fallo(e);
    }
    void cargar();
  };

  const clip = clips?.find((c) => c.ruta === abierto);
  const encendida = ajustes.captura.encendida;
  const grabando = encendida && !!estado?.juego;

  return (
    <div class="app" data-tema={ajustes.apariencia.tema} data-acento={ajustes.apariencia.acento}>
      <Luz />
      <header data-tauri-drag-region>
        <div class="marca" data-tauri-drag-region>
          <svg width="30" height="30" viewBox="0 0 30 30" aria-hidden="true">
            <defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop stop-color="var(--ac1)" /><stop offset=".55" stop-color="var(--ac)" /><stop offset="1" stop-color="var(--ac2)" /></linearGradient></defs>
            <rect width="30" height="30" rx="7" fill="url(#g)" />
            <path d="M14 9L6.5 15L14 21ZM23 9L15.5 15L23 21Z" fill="var(--tin)" />
          </svg>
          <span>Clipazo</span>
        </div>
        <nav aria-label="Secciones" class="pestanas">
          <button aria-pressed={vista !== 'ajustes'} onClick={volver}>Clips</button>
          <button aria-pressed={vista === 'ajustes'} onClick={() => setVista('ajustes')}>Ajustes</button>
        </nav>
        <span class={`ahora ${grabando ? 'vivo' : ''}`} role="status"><i />{!encendida ? 'Grabación apagada' : grabando ? `Grabando ${estado.juego}` : 'Esperando un juego'}</span>
        <div class="controles">
          <button aria-label="Minimizar" onClick={() => api.ventana('minimizar')}><Icono de="minimizar" lado={18} /></button>
          <button aria-label="Maximizar" onClick={() => api.ventana('maximizar')}><Icono de="maximizar" lado={18} /></button>
          <button class="cierra" aria-label="Cerrar la ventana" title="Cierra la ventana. Clipazo sigue grabando en la bandeja." onClick={() => api.ventana('cerrar')}><Icono de="cerrar" lado={18} /></button>
        </div>
      </header>

      {estado?.aviso && <p class="alerta">{estado.aviso}.</p>}
      {aviso && (
        <div key={aviso.texto} class={`aviso ${aviso.malo ? 'malo' : ''}`} role={aviso.malo ? 'alert' : 'status'}>
          <span class="crece">{aviso.texto}</span>
          {aviso.botones?.map(([t, hacer]) => <button key={t} class="borde" onClick={hacer}>{t}</button>)}
          <button class="icono" aria-label="Cerrar aviso" onClick={() => setAviso(undefined)}><Icono de="cerrar" /></button>
        </div>
      )}

      {vista === 'biblioteca' && (
        <Biblioteca
          clips={clips}
          estado={estado}
          ajustes={ajustes}
          guardados={guardados}
          abierto={abierto}
          cambiar={cambiar}
          guardar={(s) => void api.guardar(s).catch(fallo)}
          abrir={(c) => abrir(c.ruta)}
          editarClip={editarClip}
          tarea={tarea}
          compartir={(c, que) => void compartir(c, que)}
          mostrar={(c) => void api.mostrarArchivo(c.ruta).catch(fallo)}
          borrar={(c) => void borrar(c)}
        />
      )}
      {vista === 'editor' && clip && (
        <Editor
          key={clip.ruta}
          clip={clip}
          volver={volver}
          editarClip={editarClip}
          borrar={() => void borrar(clip)}
          fallo={fallo}
          exportado={(ruta) => avisar({ texto: 'Exportado y copiado. Pégalo con Ctrl+V en Discord, WhatsApp o donde quieras.', botones: [['Mostrar en carpeta', () => void api.mostrarArchivo(ruta).catch(fallo)]] })}
          limite={ajustes.compartir.discord_mb}
          tarea={tarea}
          compartir={(c, que) => void compartir(c, que)}
          analizado={(ruta, d) => setClips((l) => l?.map((c) => (c.ruta === ruta ? { ...c, momentos: d.momentos, onda: d.onda } : c)))}
          abrirEdit={async (ruta) => {
            await cargar();
            setAbierto(ruta);
          }}
        />
      )}
      {vista === 'ajustes' && (
        <AjustesVista ajustes={ajustes} estado={estado} cambiar={cambiar} clips={clips ?? []} inicio={inicio} abrirCarpeta={() => void api.abrirCarpeta().catch(fallo)} probarAviso={() => void api.probarAviso(ajustes.sonido.aviso).catch(fallo)} />
      )}
    </div>
  );
}

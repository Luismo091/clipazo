import { convertFileSrc, invoke, isTauri } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { Api, Evento } from './tipos';

const real: Api = {
  inicio: () => invoke('inicio'),
  estado: () => invoke('estado'),
  clips: () => invoke('clips'),
  guardar: (segundos) => invoke('guardar', { segundos }),
  cambiarAjustes: (ajustes) => invoke('cambiar_ajustes', { ajustes }),
  cambiarClip: (ruta, cambio) => invoke('cambiar_clip', { ruta, ...cambio }),
  tirar: (ruta) => invoke('tirar', { ruta }),
  recuperar: (ruta) => invoke('recuperar', { ruta }),
  exportar: (ruta, pedido) => invoke('exportar', { ruta, pedido }),
  crearEdit: (ruta) => invoke('crear_edit', { ruta }),
  abrirCarpeta: () => invoke('abrir_carpeta'),
  video: (ruta) => convertFileSrc(ruta),
  escuchar: (fn) => {
    const fin = listen<Evento>('motor', (e) => fn(e.payload));
    return () => void fin.then((f) => f());
  },
};

export let api = real;

/** En el navegador, durante el desarrollo, se usan clips de muestra. */
export async function prepararApi() {
  if (import.meta.env.DEV && !isTauri()) api = (await import('./muestra')).muestra;
}

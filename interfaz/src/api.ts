import { Channel, invoke, isTauri } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import type { Api, Evento, Paso } from './tipos';

/** La carpeta de clips, que la ventana lee como si fuera un sitio propio. */
let carpeta = '';
const direccion = (ruta: string) => `https://clips.localhost/${ruta.slice(carpeta.length + 1).split(/[\\/]/).map(encodeURIComponent).join('/')}`;

const real: Api = {
  inicio: async () => {
    const i = await invoke<Awaited<ReturnType<Api['inicio']>>>('inicio');
    carpeta = i.carpeta;
    return i;
  },
  estado: () => invoke('estado'),
  clips: () => invoke('clips'),
  guardar: (segundos) => invoke('guardar', { segundos }),
  cambiarAjustes: (ajustes) => invoke('cambiar_ajustes', { ajustes }),
  cambiarClip: (ruta, cambio) => invoke('cambiar_clip', { ruta, ...cambio }),
  tirar: (ruta) => invoke('tirar', { ruta }),
  recuperar: (ruta) => invoke('recuperar', { ruta }),
  exportar: (ruta, pedido) => invoke('exportar', { ruta, pedido }),
  crearEdit: (ruta) => invoke('crear_edit', { ruta }),
  copiar: (ruta) => invoke('copiar', { ruta }),
  analizar: (ruta) => invoke('analizar', { ruta }),
  corregir: (ruta, t, emocion) => invoke('corregir', { ruta, t, emocion }),
  programas: () => invoke('programas'),
  abrirCarpeta: () => invoke('abrir_carpeta'),
  mostrarArchivo: (ruta) => invoke('mostrar_archivo', { ruta }),
  probarAviso: (volumen) => invoke('probar_aviso', { volumen }),
  probarEnJuego: (juego) => invoke('probar_en_juego', { juego }),
  logos: async (juegos) => {
    const l = await invoke<{ juego: string; imagen: string; color: number[] | null }[]>('ver_logos', { juegos });
    return Object.fromEntries(l.map(({ juego, imagen, color }) => [juego, { imagen, color: color ? `rgb(${color.join(' ')})` : undefined }]));
  },
  graficas: () => invoke('graficas'),
  compararGraficas: () => invoke('comparar_graficas'),
  consumo: () => invoke('consumo'),
  soltarConsumo: () => invoke('soltar_consumo'),
  rendimientos: () => invoke('rendimientos'),
  medirRendimiento: (alAvanzar) => {
    const avance = new Channel<Paso>();
    avance.onmessage = alAvanzar;
    return invoke('medir_rendimiento', { avance });
  },
  lista: () => void invoke('lista'),
  ponerMiniatura: (ruta, jpeg) => invoke('poner_miniatura', { ruta, jpeg: Array.from(jpeg) }),
  video: (ruta) => direccion(ruta),
  imagen: (ruta) => direccion(ruta.replace(/\.mp4$/i, '.jpg')),
  ventana: (orden) => {
    const v = getCurrentWindow();
    void (orden === 'minimizar' ? v.minimize() : orden === 'maximizar' ? v.toggleMaximize() : v.close());
  },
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

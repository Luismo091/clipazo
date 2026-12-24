// Motor simulado para ver la interfaz en un navegador. No entra en la aplicación final.
// Los juegos son inventados; sus videos los dibuja `node herramientas/escenas.mjs`.
import type { Ajustes, Api, Clip, Evento, Logo, Medicion, Parte } from './tipos';

const hora = 3_600_000;
const clip = (n: number, juego: string, titulo: string, hace: number, segundos: number, mas: Partial<Clip> = {}): Clip => ({
  ruta: `C:\\Videos\\Clipazo\\${juego}\\${n}.mp4`,
  fecha: Date.now() - hace * hora,
  bytes: segundos * 2.5e6,
  miniatura: false,
  juego,
  titulo,
  automatico: false,
  fijado: false,
  segundos,
  ancho: 1920,
  alto: 1080,
  fps: 60,
  pistas: 3,
  momentos: [],
  ...mas,
});

const onda = (n: number, picos: number[]) => ({
  juego: Array.from({ length: 240 }, (_, i) => Math.round(8 + 9 * Math.abs(Math.sin(i * 0.37 + n)) + 8 * Math.abs(Math.sin(i * 0.05 + n))).toString(36)).join(''),
  voz: Array.from({ length: 240 }, (_, i) => Math.round(picos.reduce((a, p) => Math.max(a, 33 - Math.abs(i / 240 - p) * 420), i % 60 < 24 ? 9 + (i % 4) * 2 : 0)).toString(36)).join(''),
});

let clips: Clip[] = location.search.includes('vacio') ? [] : [
  clip(1, 'Sector Rojo', 'Clutch con un segundo', 0.1, 30, {
    fijado: true,
    automatico: true,
    momentos: [
      { t: 5.2, tipo: 'voz', fuerza: 0.45, emocion: 'sorpresa' },
      { t: 14, tipo: 'juego', fuerza: 0.4 },
      { t: 14.6, tipo: 'voz', fuerza: 0.7, emocion: 'otra' },
      { t: 21, tipo: 'voz', fuerza: 0.95, emocion: 'felicidad' },
      { t: 21.9, tipo: 'voz', fuerza: 0.4, emocion: 'risa' },
      { t: 26.5, tipo: 'voz', fuerza: 0.8, emocion: 'grito' },
    ],
    onda: onda(1, [0.18, 0.49, 0.71, 0.74, 0.89]),
  }),
  clip(2, 'Isla Cero', '', 0.5, 20, { momentos: [{ t: 11, tipo: 'marca', fuerza: 1 }], onda: onda(2, []) }),
  clip(3, 'Isla Cero', 'Edit', 26, 14, { pistas: 1, ancho: 1080, alto: 1920 }),
  clip(4, 'Sector Rojo', 'Cuatro bajas en el pasillo norte con un título bastante largo', 27, 30, { automatico: true }),
  clip(5, 'Sector Rojo', 'Cinco contra uno', 50, 42, { momentos: [{ t: 20, tipo: 'voz', fuerza: 0.9, emocion: 'grito' }, { t: 31, tipo: 'voz', fuerza: 0.8, emocion: 'felicidad' }], onda: onda(3, [0.48, 0.74]) }),
  clip(6, 'Isla Cero', 'Última isla en pie', 74, 60, { fijado: true, momentos: [{ t: 44, tipo: 'voz', fuerza: 1, emocion: 'felicidad' }], onda: onda(4, [0.73]) }),
  clip(7, 'Neón GP', 'Adelanto en la última curva', 120, 48, { automatico: true, momentos: [{ t: 30, tipo: 'voz', fuerza: 0.85, emocion: 'grito' }], onda: onda(6, [0.62]) }),
  clip(8, 'Cripta', 'Cae el Guardián', 170, 25, { momentos: [{ t: 12, tipo: 'juego', fuerza: 0.6 }], onda: onda(7, [0.2]) }),
  clip(9, 'Isla Cero', 'Aterrizaje perfecto', 200, 18, { momentos: [{ t: 9, tipo: 'voz', fuerza: 0.6, emocion: 'risa' }], onda: onda(8, [0.5]) }),
  clip(10, 'Sector Rojo', '', 260, 30, { onda: onda(9, []) }),
  clip(11, 'Neón GP', 'Récord de vuelta', 300, 35, { momentos: [{ t: 18, tipo: 'marca', fuerza: 1 }], onda: onda(10, [0.5]) }),
];
// Para ver cómo se mueve con una biblioteca grande: ?muchos
if (location.search.includes('muchos')) clips.push(...Array.from({ length: 240 }, (_, i) => clip(100 + i, i % 3 ? 'Sector Rojo' : 'Isla Cero', `Jugada ${i + 1}`, 30 + i * 2, 30, { onda: onda(i, [0.4]) })));
const tirados = new Map<string, Clip>();
let ajustes: Ajustes = {
  captura: { encendida: true, memoria: 120, clip: 30, alto: 1080, fps: 60, mbps: 20, grafica: 'auto', microfono: true, carpeta: '', detectar: true, juegos: [], ignorados: [] },
  atajos: { guardar: 'F8', marcar: 'F7' },
  automatico: { activo: true, voz: true, juego: false, sensibilidad: 0.5 },
  edicion: { activa: false, formato: 'completo', camara_lenta: true, acercar: true, bajar_juego: true, emojis: false, intensidad: 0.6 },
  sonido: { aviso: 0.7 },
  en_juego: { aviso: true, lugar: 'centro' },
  compartir: { copiar: false, discord_mb: 20 },
  marca: { activa: false, texto: '', lugar: 'abajo-derecha', fuerza: 0.6 },
  apariencia: { tema: location.search.includes('claro') ? 'claro' : 'negro', acento: 'brasa' },
};
/** Dibujos propios: los logos de verdad salen de los juegos instalados. */
const logo = (letra: string, fondo: string): Logo => ({
  imagen: `data:image/svg+xml,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><rect width="64" height="64" fill="${fondo}"/><text x="32" y="46" text-anchor="middle" font-family="sans-serif" font-weight="800" font-size="40" fill="#fff">${letra}</text></svg>`)}`,
  color: fondo,
});
const LOGOS: Record<string, Logo> = { 'Sector Rojo': logo('S', '#e2414f'), 'Isla Cero': logo('I', '#2f9fd6'), 'Neón GP': logo('N', '#d9359a'), Cripta: logo('C', '#2f8f68') };
const VIDEOS: Record<string, string> = { 'Sector Rojo': 'rift', 'Isla Cero': 'isla', 'Neón GP': 'neon', Cripta: 'cripta' };
const nacio = Date.now() - 12_000;
const oyentes = new Set<(e: Evento) => void>();
const avisar = (e: Evento) => oyentes.forEach((f) => f(e));
const espera = (ms: number) => new Promise((r) => setTimeout(r, ms));
const buscar = (ruta: string) => clips.find((c) => c.ruta === ruta)!;
const jugando = () => ajustes.captura.encendida && !location.search.includes('sinjuego');

const parte = (cpu: number, ram_mb: number, dibujo = 0, video = 0, memoria_mb = 0): Parte => ({ cpu, ram_mb, grafica: { dibujo, copia: 0, video, memoria_mb } });
const medicion = (hace: number, mas: number, perdidos = 0): Medicion => ({
  fecha: Date.now() - hace * hora,
  version: '0.4.0',
  equipo: { enchufado: true },
  ajeno: 6,
  reposo: parte(0.002, 9),
  grabando: [60, 120].map((fps, i) => ({ fps, codificador: 'NVIDIA GeForce RTX 4050 Laptop GPU', motor: parte((0.19 + i * 0.1) * mas, (76 + i * 12) * mas, 3, 35 + i * 15, 104), cinta_mb: 26, cuadros: fps * 5, perdidos })),
  guardar_ms: 22,
});
let mediciones = location.search.includes('sinmedir') ? [] : [medicion(50, 1.3, 2), medicion(26, 1)];

export const muestra: Api = {
  inicio: async () => ({ ajustes: structuredClone(ajustes), carpeta: 'C:\\Videos\\Clipazo', aviso: null, version: '0.4.0', pantalla: [1440, 165] }),
  estado: async () => {
    const avance = (Date.now() / 1000 / ajustes.captura.memoria) * 160;
    const paso = Math.floor(avance);
    const barra = (_: unknown, i: number) => {
      const x = Math.abs(Math.sin((i + paso) * 12.9898) * 43758.5453) % 1;
      return 0.15 + x * 0.3 + Math.max(0, Math.sin((i + paso) * 0.11)) * 0.5;
    };
    return {
      juego: jugando() ? 'Sector Rojo' : null,
      exe: jugando() ? 'SectorRojo.exe' : null,
      voz: location.search.includes('aprende') ? 0.4 : 1,
      momentos: jugando()
        ? ([[0, 'voz', 0.9, 'grito'], [37, 'juego', 0.5], [52, 'marca', 1], [66, 'voz', 0.4, 'risa'], [80, 'voz', 0.45, 'sorpresa']] as const)
            .map(([d, tipo, fuerza, emocion]) => ({ id: d, tipo, fuerza, emocion, hace: ((Date.now() - nacio) / 1000 + d) % 120 }))
            .filter((m) => m.hace < ajustes.captura.memoria)
        : [],
      codificador: jugando() ? 'NVIDIA GeForce RTX 4050 Laptop GPU' : '',
      alto: jugando() ? 1080 : 0,
      fps: ajustes.captura.fps,
      desde: jugando() ? (Date.now() - nacio) / 1000 : 0,
      fase: avance % 1,
      ram_mb: jugando() ? 306 : 0,
      cubre: jugando() ? ajustes.captura.memoria : 0,
      barras: Array.from({ length: 170 }, jugando() ? barra : () => 0),
      perdidos: 0,
      cpu: jugando() ? 0.4 : 0,
      ram_total_mb: jugando() ? 470 : 9,
      aviso: null,
    };
  },
  clips: async () => structuredClone(clips),
  guardar: async (s) => {
    await espera(60);
    if (!jugando()) return avisar({ tipo: 'error', dato: 'Todavía no hay ningún juego grabándose' });
    const c = clip(Date.now(), 'Sector Rojo', '', 0, s);
    clips = [c, ...clips];
    avisar({ tipo: 'clip', dato: { ruta: c.ruta, segundos: s, bytes: c.bytes, tardo_ms: 41, automatico: false, copiado: ajustes.compartir.copiar } });
  },
  cambiarAjustes: async (a) => void (ajustes = structuredClone(a)),
  cambiarClip: async (ruta, cambio) => void Object.assign(buscar(ruta), cambio),
  tirar: async (ruta) => {
    tirados.set(ruta, buscar(ruta));
    clips = clips.filter((c) => c.ruta !== ruta);
  },
  recuperar: async (ruta) => {
    clips = [...clips, tirados.get(ruta)!].sort((a, b) => b.fecha - a.fecha);
  },
  exportar: async (ruta, p) => {
    await espera(500);
    if (p.texto === 'error') throw 'No encontré ffmpeg. Instálalo para crear edits y exportar';
    return ruta;
  },
  crearEdit: async (ruta) => {
    await espera(500);
    const c = buscar(ruta);
    const e = { ...c, ruta: ruta.replace('.mp4', ' edit.mp4'), titulo: 'Edit', fijado: false, segundos: 14, pistas: 1, momentos: [], fecha: Date.now() };
    clips = [e, ...clips];
    return e.ruta;
  },
  copiar: () => espera(120).then(() => {}),
  corregir: async (ruta, t, emocion) => {
    const c = buscar(ruta);
    c.momentos = c.momentos.filter((m) => emocion || m.t !== t).map((m) => (m.t === t ? { ...m, tipo: m.tipo === 'juego' ? 'marca' : m.tipo, emocion: emocion! } : m));
    return structuredClone(c);
  },
  analizar: async (ruta) => {
    await espera(700);
    return Object.assign(buscar(ruta), { onda: onda(5, [0.4]), momentos: [{ t: buscar(ruta).segundos * 0.4, tipo: 'voz', fuerza: 0.8, emocion: 'grito' }] });
  },
  programas: async () => [
    { exe: 'chrome.exe', titulo: 'Guía de mapas - Google Chrome', juego: null },
    { exe: 'SectorRojo.exe', titulo: 'Sector Rojo', juego: 'Sector Rojo' },
    { exe: 'MiJuegoIndie.exe', titulo: 'Mi juego indie', juego: null },
  ],
  abrirCarpeta: async () => {},
  mostrarArchivo: async () => {},
  probarAviso: async () => {},
  probarEnJuego: async () => {},
  logos: async (juegos) => Object.fromEntries(juegos.filter((j) => LOGOS[j]).map((j) => [j, LOGOS[j]])),
  graficas: async () => [
    { id: 'NVIDIA GeForce RTX 4050 Laptop GPU', nombre: 'NVIDIA GeForce RTX 4050 Laptop GPU', pantalla: true },
    { id: 'AMD Radeon(TM) Graphics', nombre: 'AMD Radeon(TM) Graphics', pantalla: false },
    { id: 'procesador', nombre: 'Procesador', pantalla: false },
  ],
  compararGraficas: async () => {
    await espera(1500);
    return [
      { id: 'NVIDIA GeForce RTX 4050 Laptop GPU', fps: 578, error: null },
      { id: 'AMD Radeon(TM) Graphics', fps: 164, error: null },
      { id: 'procesador', fps: 0, error: 'no admite 240 fps' },
    ];
  },
  consumo: async () => {
    const t = Date.now() / 1000;
    const pulso = Math.max(0, Math.sin(t / 7)) ** 6;
    return { motor: jugando() ? parte(0.28 + 0.1 * Math.sin(t / 3) + pulso * 0.5, 320 + 6 * Math.sin(t / 20), 3 + Math.sin(t), 35 + 4 * Math.sin(t / 2), 104) : parte(0.002, 9), ventana: parte(0.35 + 0.25 * Math.sin(t * 1.7) ** 2, 168 + 9 * Math.sin(t / 9), 1), edits: location.search.includes('edit') ? parte(9, 240) : parte(0, 0) };
  },
  soltarConsumo: async () => {},
  rendimientos: async () => structuredClone(mediciones),
  medirRendimiento: async (avance) => {
    for (const [i, titulo] of ['Sin grabar', 'Grabando a 60 cuadros por segundo', 'Grabando a 120 cuadros por segundo', 'Guardando un clip de prueba'].entries()) {
      avance({ titulo, avance: i / 4 });
      await espera(1200);
    }
    return (mediciones = [...mediciones, medicion(0, 0.9 + Math.random() * 0.3)].slice(-20));
  },
  lista: () => {},
  ponerMiniatura: async () => {},
  imagen: () => '',
  ventana: () => {},
  video: (ruta) => `/muestras/${buscar(ruta)?.alto === 1920 ? 'vertical' : VIDEOS[ruta.split('\\')[3]]}.mp4`,
  escuchar: (fn) => {
    oyentes.add(fn);
    return () => void oyentes.delete(fn);
  },
};

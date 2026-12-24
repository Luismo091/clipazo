export type Formato = 'completo' | 'vertical' | 'cuadrado';
export type TipoMomento = 'voz' | 'juego' | 'marca';

export interface Clip {
  ruta: string;
  fecha: number;
  bytes: number;
  /** Ya tiene su imagen guardada junto al video. */
  miniatura: boolean;
  juego: string;
  titulo: string;
  automatico: boolean;
  fijado: boolean;
  segundos: number;
  ancho: number;
  alto: number;
  fps: number;
  pistas: number;
  momentos: { t: number; tipo: TipoMomento; fuerza: number }[];
  /** Volumen del juego y de la voz: 240 puntos, de `0` a `z`. */
  onda?: { juego: string; voz: string };
}

export interface Ajustes {
  captura: {
    encendida: boolean;
    memoria: number;
    clip: number;
    alto: number;
    fps: number;
    mbps: number;
    microfono: boolean;
    carpeta: string;
    detectar: boolean;
    juegos: string[];
    ignorados: string[];
  };
  atajos: { guardar: string; marcar: string };
  automatico: { activo: boolean; voz: boolean; juego: boolean; sensibilidad: number };
  edicion: {
    activa: boolean;
    formato: Formato;
    camara_lenta: boolean;
    acercar: boolean;
    bajar_juego: boolean;
    intensidad: number;
  };
  /** Volumen del aviso al guardar: 0 lo apaga. */
  sonido: { aviso: number };
  compartir: { copiar: boolean; discord_mb: number };
  apariencia: { tema: string; acento: string };
}

export interface Estado {
  juego: string | null;
  exe: string | null;
  /** Reacciones que siguen en la cinta; `hace` está en segundos. */
  momentos: { id: number; hace: number; tipo: TipoMomento; fuerza: number }[];
  /** Cuánto conoce tu voz, de 0 a 1. Nada con el micrófono apagado. */
  voz: number | null;
  codificador: string;
  ram_mb: number;
  cubre: number;
  barras: number[];
  perdidos: number;
  /** Lo que gasta el motor ahora: porcentaje del procesador y megabytes. */
  cpu: number;
  ram_total_mb: number;
  aviso: string | null;
}

export interface Pedido {
  ini: number;
  fin: number;
  formato: Formato;
  texto: string;
  equipo: number;
  microfono: number;
  max_mb: number | null;
}

export type Evento =
  | { tipo: 'grabando' | 'fin' | 'edit' | 'error'; dato: string }
  | { tipo: 'clip'; dato: { ruta: string; segundos: number; bytes: number; tardo_ms: number; automatico: boolean; copiado: boolean } };

export interface Programa {
  exe: string;
  titulo: string;
  juego: string | null;
}

export interface Api {
  inicio(): Promise<{ ajustes: Ajustes; carpeta: string; aviso: string | null; version: string; pantalla: [alto: number, hz: number] }>;
  estado(): Promise<Estado>;
  clips(): Promise<Clip[]>;
  guardar(segundos: number): Promise<void>;
  cambiarAjustes(a: Ajustes): Promise<void>;
  cambiarClip(ruta: string, cambio: { titulo?: string; fijado?: boolean }): Promise<void>;
  tirar(ruta: string): Promise<void>;
  recuperar(ruta: string): Promise<void>;
  exportar(ruta: string, pedido: Pedido): Promise<string>;
  crearEdit(ruta: string): Promise<string>;
  copiar(ruta: string): Promise<void>;
  analizar(ruta: string): Promise<Pick<Clip, 'momentos' | 'onda'>>;
  programas(): Promise<Programa[]>;
  abrirCarpeta(): Promise<void>;
  mostrarArchivo(ruta: string): Promise<void>;
  probarAviso(volumen: number): Promise<void>;
  ponerMiniatura(ruta: string, jpeg: Uint8Array): Promise<void>;
  video(ruta: string): string;
  imagen(ruta: string): string;
  ventana(orden: 'minimizar' | 'maximizar' | 'cerrar'): void;
  escuchar(fn: (e: Evento) => void): () => void;
}

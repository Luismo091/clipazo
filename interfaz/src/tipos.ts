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
    juegos: string[];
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
  apariencia: { tema: string; acento: string };
}

export interface Estado {
  juego: string | null;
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
  | { tipo: 'clip'; dato: { ruta: string; segundos: number; bytes: number; tardo_ms: number; automatico: boolean } };

export interface Api {
  inicio(): Promise<{ ajustes: Ajustes; carpeta: string; aviso: string | null }>;
  estado(): Promise<Estado>;
  clips(): Promise<Clip[]>;
  guardar(segundos: number): Promise<void>;
  cambiarAjustes(a: Ajustes): Promise<void>;
  cambiarClip(ruta: string, cambio: { titulo?: string; fijado?: boolean }): Promise<void>;
  tirar(ruta: string): Promise<void>;
  recuperar(ruta: string): Promise<void>;
  exportar(ruta: string, pedido: Pedido): Promise<string>;
  crearEdit(ruta: string): Promise<string>;
  abrirCarpeta(): Promise<void>;
  mostrarArchivo(ruta: string): Promise<void>;
  probarAviso(volumen: number): Promise<void>;
  ponerMiniatura(ruta: string, jpeg: Uint8Array): Promise<void>;
  video(ruta: string): string;
  imagen(ruta: string): string;
  ventana(orden: 'minimizar' | 'maximizar' | 'cerrar'): void;
  escuchar(fn: (e: Evento) => void): () => void;
}

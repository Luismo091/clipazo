export type Formato = 'completo' | 'vertical' | 'cuadrado';
export type Esquina = 'arriba-izquierda' | 'arriba-derecha' | 'abajo-izquierda' | 'abajo-derecha';
export type TipoMomento = 'voz' | 'juego' | 'marca';
export type Emocion = 'grito' | 'risa' | 'felicidad' | 'sorpresa' | 'rabia' | 'otra';
export interface Momento {
  t: number;
  tipo: TipoMomento;
  fuerza: number;
  emocion?: Emocion;
}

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
  momentos: Momento[];
  /** Volumen del juego y de la voz: 240 puntos, de `0` a `z`. */
  onda?: { juego: string; voz: string };
  /** Ya lleva la marca de agua en la imagen. */
  marcado?: boolean;
}

export interface Ajustes {
  captura: {
    encendida: boolean;
    memoria: number;
    clip: number;
    alto: number;
    fps: number;
    mbps: number;
    /** `auto`, `procesador` o el nombre de una gráfica. */
    grafica: string;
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
    /** Pone sobre el video el emoji de cada reacción. */
    emojis: boolean;
    intensidad: number;
  };
  /** Volumen del aviso al guardar: 0 lo apaga. */
  sonido: { aviso: number };
  /** El aviso que sale sobre el juego. */
  en_juego: { aviso: boolean; lugar: 'izquierda' | 'centro' | 'derecha' };
  compartir: { copiar: boolean; discord_mb: number };
  /** La marca de agua. `fuerza` va de 0.2 a 1. */
  marca: { activa: boolean; texto: string; lugar: Esquina; fuerza: number };
  apariencia: { tema: string; acento: string };
}

export interface Estado {
  juego: string | null;
  exe: string | null;
  /** Reacciones que siguen en la cinta; `hace` está en segundos. */
  momentos: { id: number; hace: number; tipo: TipoMomento; fuerza: number; emocion?: Emocion }[];
  /** Cuánto conoce tu voz, de 0 a 1. Nada con el micrófono apagado. */
  voz: number | null;
  /** Quién comprime el video. */
  codificador: string;
  alto: number;
  fps: number;
  /** Segundos desde que empezó a grabar. */
  desde: number;
  ram_mb: number;
  cubre: number;
  barras: number[];
  /** Cuánto va de la última barra, de 0 a 1. */
  fase: number;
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
  /** Solo se pone si además está encendida en los ajustes. */
  marca: boolean;
}

export type Evento =
  | { tipo: 'grabando' | 'fin' | 'edit' | 'logo' | 'error'; dato: string }
  | { tipo: 'clip'; dato: { ruta: string; segundos: number; bytes: number; tardo_ms: number; automatico: boolean; copiado: boolean } };

export interface Logo {
  imagen: string;
  /** Su color más vivo. Nada si es blanco, negro o gris. */
  color?: string;
}

export interface Grafica {
  id: string;
  nombre: string;
  /** Es la que dibuja la pantalla. */
  pantalla: boolean;
}

export interface Medida {
  id: string;
  /** Cuadros por segundo a toda marcha. Cero si no pudo. */
  fps: number;
  error: string | null;
}

/** Lo que gasta una parte de Clipazo. */
export interface Parte {
  /** Porcentaje de todo el procesador. */
  cpu: number;
  /** Lo que de verdad está en la RAM, como en el Administrador de tareas. */
  ram_mb: number;
  grafica: { dibujo: number; copia: number; video: number; memoria_mb: number };
}

export interface Consumo {
  motor: Parte;
  ventana: Parte;
  edits: Parte;
}

export interface Medicion {
  fecha: number;
  version: string;
  equipo: { enchufado: boolean };
  /** Lo que usaban los demás programas mientras se medía. */
  ajeno: number;
  reposo: Parte;
  grabando: { fps: number; codificador: string; motor: Parte; cinta_mb: number; cuadros: number; perdidos: number }[];
  guardar_ms: number;
}

export interface Paso {
  titulo: string;
  avance: number;
}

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
  /** Cambia la emoción del momento que está en `t`. Sin emoción, lo quita. */
  corregir(ruta: string, t: number, emocion: Emocion | null): Promise<Pick<Clip, 'momentos' | 'onda'>>;
  programas(): Promise<Programa[]>;
  abrirCarpeta(): Promise<void>;
  mostrarArchivo(ruta: string): Promise<void>;
  probarAviso(volumen: number): Promise<void>;
  probarEnJuego(juego: string): Promise<void>;
  logos(juegos: string[]): Promise<Record<string, Logo>>;
  graficas(): Promise<Grafica[]>;
  compararGraficas(): Promise<Medida[]>;
  /** Nada la primera vez: todavía no hay con qué comparar. */
  consumo(): Promise<Consumo | null>;
  soltarConsumo(): Promise<void>;
  /** De la más vieja a la más nueva. */
  rendimientos(): Promise<Medicion[]>;
  medirRendimiento(avance: (p: Paso) => void): Promise<Medicion[]>;
  /** La interfaz ya tiene algo que mostrar. */
  lista(): void;
  ponerMiniatura(ruta: string, jpeg: Uint8Array): Promise<void>;
  video(ruta: string): string;
  imagen(ruta: string): string;
  ventana(orden: 'minimizar' | 'maximizar' | 'cerrar'): void;
  escuchar(fn: (e: Evento) => void): () => void;
}

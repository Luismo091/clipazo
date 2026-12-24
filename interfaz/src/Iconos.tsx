import type { TipoMomento } from './tipos';

const TRAZOS = {
  volver: 'M17 10H4M9 4L3.5 10L9 16',
  borrar: 'M3 5H17M8 5V2.5H12V5M5 5L6 17.5H14L15 5M8.4 8.5V14M11.6 8.5V14',
  buscar: 'M8.5 14.5A6 6 0 1 0 8.5 2.5A6 6 0 0 0 8.5 14.5ZM13 13L17.5 17.5',
  cerrar: 'M5 5L15 15M15 5L5 15',
  minimizar: 'M4.5 10H15.5',
  maximizar: 'M5 5H15V15H5Z',
  magia: 'M8 3L9.6 7.4L14 9L9.6 10.6L8 15L6.4 10.6L2 9L6.4 7.4ZM15 12L15.8 14.2L18 15L15.8 15.8L15 18L14.2 15.8L12 15L14.2 14.2Z',
  tijera: 'M4 3V17M16 3V17M4 6H8M4 14H8M16 6H12M16 14H12',
  sonido: 'M3 8H6L10 4.5V15.5L6 12H3ZM13 7.5C14.2 9 14.2 11 13 12.5M15.2 5.5C17.8 8 17.8 12 15.2 14.5',
  copiar: 'M7 7H17V17H7ZM13 7V3H3V13H7',
  discord: 'M4 4.5H16V13.5H10.5L7 17V13.5H4ZM7.5 9H7.6M12.4 9H12.5',
  vertical: 'M6 2.5H14V17.5H6ZM9 15H11',
  carpeta: 'M2.5 16V4H8L10 6.5H17.5V16Z',
  mas: 'M4.5 10H4.6M10 10H10.1M15.5 10H15.6',
  mando: 'M6.5 5.5H13.5C16.5 5.5 18 8.5 18.3 12.2C18.5 15 16 15.8 14.6 13.8L13.4 12H6.6L5.4 13.8C4 15.8 1.5 15 1.7 12.2C2 8.5 3.5 5.5 6.5 5.5ZM6.6 7.4V10.2M5.2 8.8H8M12.4 9.6H12.5M14.4 7.9H14.5',
  carrete: 'M2.5 4.5H17.5V15.5H2.5ZM6 4.5V15.5M14 4.5V15.5M2.5 8.2H6M2.5 11.8H6M14 8.2H17.5M14 11.8H17.5',
  atras: 'M12.5 4.5L7 10L12.5 15.5',
  adelante: 'M7.5 4.5L13 10L7.5 15.5',
  mudo: 'M3 8H6L10 4.5V15.5L6 12H3ZM13 8L17 12M17 8L13 12',
} as const;

export const Icono = ({ de, lado = 20 }: { de: keyof typeof TRAZOS; lado?: number }) => (
  <svg class="trazo" width={lado} height={lado} viewBox="0 0 20 20" aria-hidden="true"><path d={TRAZOS[de]} /></svg>
);

export const Fijar = ({ on }: { on: boolean }) => (
  <svg class={`trazo fijar ${on ? 'on' : ''}`} width="20" height="20" viewBox="0 0 20 20" aria-hidden="true"><path d="M5 2.5H15V17.5L10 13.5L5 17.5Z" /></svg>
);

/** El visto se dibuja solo al aparecer. */
export const Visto = () => (
  <svg class="trazo visto" width="20" height="20" viewBox="0 0 20 20" aria-hidden="true"><path pathLength={1} d="M3.5 10.5L8 15L16.5 5.5" /></svg>
);

/** Las dos mitades del triángulo se convierten en las barras de la pausa. */
export const Play = ({ corre = false }: { corre?: boolean }) => (
  <svg class={`play-ico ${corre ? 'corre' : ''}`} width="20" height="20" viewBox="0 0 20 20" aria-hidden="true"><path /></svg>
);

export const MOMENTO: Record<TipoMomento, [string, string]> = {
  voz: ['Reacción de voz', 'M6 7H20V16H13L9 20V16H6Z'],
  juego: ['Sonido fuerte del juego', 'M13 5L15.3 10.2L21 10.8L16.7 14.5L18 20L13 17.1L8 20L9.3 14.5L5 10.8L10.7 10.2Z'],
  marca: ['Marcado por ti', 'M8.5 6H17.5V20L13 16.5L8.5 20Z'],
};

export const Marca = ({ tipo, lado = 26 }: { tipo: TipoMomento; lado?: number }) => (
  <svg class="marca-ico" width={lado} height={lado} viewBox="0 0 26 26" aria-hidden="true"><circle cx="13" cy="13" r="12" /><path d={MOMENTO[tipo][1]} /></svg>
);

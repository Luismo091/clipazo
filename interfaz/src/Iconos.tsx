import type { TipoMomento } from './tipos';

export const Fijar = ({ on }: { on: boolean }) => (
  <svg width="20" height="20" viewBox="0 0 20 20" aria-hidden="true"><path class={on ? 'lleno' : ''} d="M5 2H15V18L10 14L5 18Z" /></svg>
);

export const MOMENTO: Record<TipoMomento, [string, string]> = {
  voz: ['Reacción de voz', 'M6 7H20V16H13L9 20V16H6Z'],
  juego: ['Sonido fuerte del juego', 'M13 5L15.3 10.2L21 10.8L16.7 14.5L18 20L13 17.1L8 20L9.3 14.5L5 10.8L10.7 10.2Z'],
  marca: ['Marcado por ti', 'M8.5 6H17.5V20L13 16.5L8.5 20Z'],
};

/** El logo de Clipazo. Las flechas rebobinan de verdad cuando algo pasa. */
export function Emblema({ vivo, guardados }: { vivo: boolean; guardados: number }) {
  return (
    <span class={`emblema ${vivo ? 'vivo' : ''} ${guardados ? 'rebobina' : ''}`} key={guardados} aria-hidden="true">
      <i class="luz-e" />
      {[0, 1, 2].map((n) => <svg key={n} class="flecha" viewBox="0 0 30 30"><path d="M14 9L6.5 15L14 21Z" /></svg>)}
    </span>
  );
}

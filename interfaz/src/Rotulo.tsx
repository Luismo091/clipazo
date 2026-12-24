/** Parte el texto igual que `renglones` en `nucleo/src/exportar.rs`: así se ve lo que va a salir. */
function renglones(texto: string, razon: number): [string[], number] {
  const largo = (t: string) => [...t].length;
  const cabe = (n: number) => Math.min(1 / 18, (0.88 * razon) / (0.6 * n));
  if (cabe(largo(texto)) >= 1 / 18) return [[texto], 1 / 18];
  const cortes = [...texto.matchAll(/ /g)].map(({ index: i }) => [texto.slice(0, i).trimEnd(), texto.slice(i).trimStart()]);
  if (!cortes.length) return [[texto], cabe(largo(texto))];
  const mayor = (l: string[]) => Math.max(...l.map(largo));
  const mejor = cortes.reduce((a, b) => (mayor(b) < mayor(a) ? b : a));
  return [mejor, cabe(mayor(mejor))];
}

export function Rotulo({ texto, razon }: { texto: string; razon: number }) {
  if (!texto.trim()) return null;
  const [lineas, letra] = renglones(texto.trim(), razon);
  return <div class={`rotulo ${razon < 1 ? 'alto' : ''}`}><p style={{ fontSize: `${letra * 100}cqh` }}>{lineas.map((l, i) => <span key={i}>{l}</span>)}</p></div>;
}

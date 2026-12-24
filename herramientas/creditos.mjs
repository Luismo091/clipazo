// Junta los créditos y las licencias de todo lo que va dentro de Clipazo.
//
//   node herramientas/creditos.mjs
//
// Escribe interfaz/src/creditos.json (la lista) e interfaz/src/licencias.txt (los textos completos).
// Hay que correrlo de nuevo cada vez que cambian las dependencias.

import { execFileSync } from 'node:child_process';
import { existsSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const raiz = join(dirname(fileURLToPath(import.meta.url)), '..');
const metadatos = JSON.parse(
  execFileSync('cargo', ['metadata', '--format-version', '1', '--locked', '--filter-platform', 'x86_64-pc-windows-msvc'], { cwd: raiz, maxBuffer: 1 << 28 }),
);
const paquetes = new Map(metadatos.packages.map((p) => [p.id, p]));
const nodos = new Map(metadatos.resolve.nodes.map((n) => [n.id, n]));

// Solo lo que termina dentro del programa: ni pruebas ni herramientas de compilación.
const vistos = new Set();
const recorrer = (id) => {
  if (vistos.has(id)) return;
  vistos.add(id);
  for (const d of nodos.get(id).deps) if (d.dep_kinds.some((k) => k.kind === null)) recorrer(d.pkg);
};
recorrer(metadatos.packages.find((p) => p.name === 'clipazo').id);

const textos = (carpeta) =>
  readdirSync(carpeta)
    .filter((f) => /^(licen[cs]e|copying|notice|unlicense|copyright)/i.test(f) && !/\.(rs|toml|spdx|html)$/i.test(f))
    .map((f) => { try { return readFileSync(join(carpeta, f), 'utf8'); } catch { return ''; } })
    .map((t) => t.replace(/\r\n/g, '\n').trim())
    .filter(Boolean);

const lista = [...vistos].map((id) => paquetes.get(id)).filter((p) => p.source).map((p) => ({
  nombre: p.name,
  version: p.version,
  licencia: (p.license ?? 'Ver texto').replace(/\s*\/\s*/g, ' OR '),
  sitio: p.repository ?? p.homepage ?? `https://crates.io/crates/${p.name}`,
  autores: p.authors.map((a) => a.replace(/\s*<.*?>/, '')).join(', '),
  textos: textos(dirname(p.manifest_path)),
}));

const { dependencies } = JSON.parse(readFileSync(join(raiz, 'interfaz/package.json'), 'utf8'));
for (const nombre of Object.keys(dependencies)) {
  const carpeta = join(raiz, 'interfaz/node_modules', nombre);
  const p = JSON.parse(readFileSync(join(carpeta, 'package.json'), 'utf8'));
  const sitio = typeof p.repository === 'string' ? p.repository : (p.repository?.url ?? p.homepage);
  lista.push({ nombre, version: p.version, licencia: p.license, sitio: sitio.replace(/^git\+|\.git$/g, ''), autores: '', textos: existsSync(carpeta) ? textos(carpeta) : [] });
}
// motor/src/nvidia.rs describe en Rust las estructuras de esta cabecera.
lista.push({
  nombre: 'nvEncodeAPI.h', version: '13.1', licencia: 'MIT', sitio: 'https://developer.nvidia.com/video-codec-sdk', autores: '2010-2026 NVIDIA Corporation', textos: [],
});
lista.sort((a, b) => a.nombre.localeCompare(b.nombre) || a.version.localeCompare(b.version));

// Unos pocos paquetes no traen el texto: se toma el de su mismo repositorio, el de otro con la
// misma licencia si no nombra a nadie, o el de la MIT con el nombre de sus autores.
const MIT = (autores) => `MIT License

Copyright (c) ${autores}

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.`;
for (const p of lista.filter((p) => !p.textos.length)) {
  const con = lista.filter((q) => q.textos.length && q.licencia === p.licencia);
  const par = con.find((q) => q.sitio === p.sitio) ?? (p.licencia === 'MPL-2.0' ? con[0] : undefined);
  if (par) p.textos = [...par.textos];
  else if (p.licencia === 'MIT') p.textos = [MIT(p.autores || p.nombre)];
  else throw new Error(`Falta el texto de la licencia de ${p.nombre} (${p.licencia})`);
}

// Muchas comparten el mismo texto: cada uno se escribe una sola vez.
const grupos = new Map();
for (const p of lista) {
  for (const t of p.textos) {
    const clave = t.replace(/\s+/g, ' ');
    if (!grupos.has(clave)) grupos.set(clave, { texto: t, usan: [] });
    grupos.get(clave).usan.push(`${p.nombre} ${p.version}`);
  }
}
const linea = '='.repeat(78);
const partes = [...grupos.values()].sort((a, b) => b.usan.length - a.usan.length).map((g) => `${linea}\n${g.usan.join(', ')}\n${linea}\n\n${g.texto}\n`);
const cabeza = `Clipazo incluye estos programas de otras personas, cada uno con su propia licencia.
Se usan sin modificar. El código de cada uno está en la dirección indicada.

${lista.map((p) => `- ${p.nombre} ${p.version} (${p.licencia}) ${p.sitio}`).join('\n')}

`;
writeFileSync(join(raiz, 'interfaz/src/licencias.txt'), cabeza + partes.join('\n'));
const corta = lista.map(({ nombre, version, licencia, sitio }) => ({ nombre, version, licencia, sitio }));
writeFileSync(join(raiz, 'interfaz/src/creditos.json'), `[\n${corta.map((p) => `  ${JSON.stringify(p)}`).join(',\n')}\n]\n`);
const cuenta = {};
for (const p of lista) cuenta[p.licencia] = (cuenta[p.licencia] ?? 0) + 1;
console.log(`${lista.length} componentes, ${grupos.size} textos`);
console.log(cuenta);

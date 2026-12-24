import { useState } from 'preact/hooks';
import lista from './creditos.json';

const PRINCIPALES: [string, string, string][] = [
  ['Rust', 'El lenguaje del motor. The Rust Project Developers.', 'MIT o Apache 2.0'],
  ['Tauri', 'La ventana y la bandeja. Tauri Programme, The Commons Conservancy.', 'MIT o Apache 2.0'],
  ['Preact', 'La interfaz. Jason Miller y colaboradores.', 'MIT'],
  ['windows-rs', 'La conexión con Windows. Microsoft.', 'MIT o Apache 2.0'],
  ['webview2-com', 'Los ajustes finos de la ventana. Bill Avery.', 'MIT'],
  ['NVENC', 'La forma de hablarle al compresor de las tarjetas NVIDIA. NVIDIA Corporation.', 'MIT, la cabecera'],
  ['Bai Jamjuree', 'La tipografía. Cadson Demak, por medio de Fontsource.', 'SIL Open Font License 1.1'],
];

export function Creditos({ version }: { version: string }) {
  const [textos, setTextos] = useState<string>();
  const [pide, setPide] = useState(false);
  const ver = async () => {
    if (textos !== undefined) return setTextos(undefined);
    setPide(true);
    // Pesa cerca de 400 KB: solo se carga si alguien lo quiere leer.
    setTextos((await import('./licencias.txt?raw')).default);
    setPide(false);
  };
  return (
    <>
      <p class="lema">Clipazo {version} existe gracias al trabajo de mucha gente que comparte su código.</p>
      <dl class="creditos">
        {PRINCIPALES.map(([n, q, l]) => <div key={n}><dt>{n}</dt><dd>{q}<span class="sua">{l}</span></dd></div>)}
        <div><dt>FFmpeg</dt><dd>Exporta y crea los edits. Es un programa aparte que instalas tú: Clipazo no lo incluye.<span class="sua">LGPL 2.1 o GPL 2, según la versión</span></dd></div>
        <div><dt>WebView2</dt><dd>Muestra la ventana. Viene con Windows y es de Microsoft.<span class="sua">Términos de Microsoft</span></dd></div>
      </dl>
      <p class="sua">Los sonidos, los íconos y el logo son propios de Clipazo. El logo de cada juego se lee del juego instalado en tu equipo: Clipazo no trae ninguno.</p>
      <div class="col">
        <h2>Todos los componentes ({lista.length})</h2>
        <ul class="componentes">{lista.map((c) => <li key={c.nombre + c.version}><span>{c.nombre} <span class="sua">{c.version}</span></span><span class="sua">{c.licencia}</span></li>)}</ul>
        <div><button class="borde" aria-expanded={textos !== undefined} disabled={pide} onClick={ver}>{pide ? 'Abriendo…' : textos === undefined ? 'Leer las licencias completas' : 'Ocultar las licencias'}</button></div>
        {textos !== undefined && <pre class="licencias" tabIndex={0}>{textos}</pre>}
      </div>
      <p class="sua">Clipazo no está afiliado a Riot Games, Epic Games, Discord, Steam ni a ningún otro juego o servicio que menciona. Sus nombres y marcas son de sus dueños.</p>
    </>
  );
}

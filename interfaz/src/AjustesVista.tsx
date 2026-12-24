import type { ComponentChildren } from 'preact';
import { useState } from 'preact/hooks';
import { Rango, Segmento as Grupo } from './Controles';
import type { Ajustes, Clip, Estado, Formato } from './tipos';
import { type Calidad, CALIDADES, calidadDe, mbpsDe, mbPorSegundo, num, peso, tiempo } from './util';

interface Props {
  ajustes: Ajustes;
  estado?: Estado;
  cambiar: (a: Ajustes) => void;
  clips: Clip[];
  carpeta: string;
  abrirCarpeta: () => void;
  probarAviso: () => void;
}

const SECCIONES = ['Captura', 'Edits automáticos', 'Atajos', 'Sonido', 'Almacenamiento', 'Apariencia'] as const;
const FABRICA = { guardar: 'F8', marcar: 'F7' };

function Casilla({ on, poner, titulo, nota }: { on: boolean; poner: (v: boolean) => void; titulo: string; nota: string }) {
  return (
    <label class="casilla">
      <input type="checkbox" checked={on} onChange={(e) => poner(e.currentTarget.checked)} />
      <span><strong>{titulo}</strong><span class="sua">{nota}</span></span>
    </label>
  );
}

function Opcion({ titulo, nota, children }: { titulo: string; nota: string; children: ComponentChildren }) {
  return <div class="opcion"><div><strong>{titulo}</strong><span class="sua">{nota}</span></div>{children}</div>;
}

const ESPECIALES: Record<string, string> = { Insert: 'Insert', Home: 'Home', End: 'End', Pause: 'Pause' };

/** Traduce la tecla al formato del motor, o explica por qué no sirve. */
function leerTecla(e: KeyboardEvent): { atajo?: string; error?: string } {
  const t = /^F\d{1,2}$/.test(e.key) ? e.key : (ESPECIALES[e.key] ?? e.code.match(/^(?:Key|Digit)(.)$/)?.[1]);
  if (!t) return { error: 'Usa una letra, un número, F1 a F24, Insert, Home, End o Pause.' };
  const con = (e.ctrlKey ? 'Ctrl+' : '') + (e.altKey ? 'Alt+' : '') + (e.shiftKey ? 'Shift+' : '');
  if (t.length === 1 && !e.ctrlKey && !e.altKey) return { error: 'Combina esa tecla con Ctrl o Alt, o no podrás escribirla.' };
  return { atajo: con + t };
}

function Atajo({ titulo, nota, valor, otro, fabrica, poner }: { titulo: string; nota: string; valor: string; otro: string; fabrica: string; poner: (v: string) => void }) {
  const [oye, setOye] = useState(false);
  const [error, setError] = useState('');
  const elegir = (t: string) => {
    if (t === otro) return setError('Esa tecla ya hace otra cosa en Clipazo.');
    setError('');
    setOye(false);
    poner(t);
  };
  return (
    <Opcion titulo={titulo} nota={error || nota}>
      <div class="fila">
        {!oye && valor !== fabrica && <button class="sua" onClick={() => elegir(fabrica)}>Restablecer</button>}
        <button
          class={`borde tecla ${oye ? 'oye' : ''}`}
          aria-label={`${titulo}: ${valor}. Cambiar`}
          onClick={() => setOye(true)}
          onBlur={() => { setOye(false); setError(''); }}
          onKeyDown={(e) => {
            if (!oye || ['Shift', 'Control', 'Alt', 'AltGraph', 'Meta'].includes(e.key)) return;
            if (e.key === 'Tab') return;
            e.preventDefault();
            if (e.key === 'Escape') { setError(''); return setOye(false); }
            const r = leerTecla(e);
            if (r.atajo) elegir(r.atajo);
            else setError(r.error!);
          }}
        >
          {oye ? <span>Presiona la tecla</span> : valor.split('+').map((p) => <span key={p}>{p}</span>)}
        </button>
      </div>
    </Opcion>
  );
}

export function AjustesVista({ ajustes: a, estado, cambiar, clips, carpeta, abrirCarpeta, probarAviso }: Props) {
  const [seccion, setSeccion] = useState<(typeof SECCIONES)[number]>('Captura');
  const captura = (c: Partial<Ajustes['captura']>) => cambiar({ ...a, captura: { ...a.captura, ...c } });
  const auto = (c: Partial<Ajustes['automatico']>) => cambiar({ ...a, automatico: { ...a.automatico, ...c } });
  const edicion = (c: Partial<Ajustes['edicion']>) => cambiar({ ...a, edicion: { ...a.edicion, ...c } });
  const { memoria, clip, alto, fps, mbps, encendida, microfono } = a.captura;
  const calidad = calidadDe(a.captura);
  const video = (c: { calidad?: Calidad; alto?: number; fps?: number }) => {
    const n = { calidad, alto, fps, ...c };
    captura({ alto: n.alto, fps: n.fps, mbps: mbpsDe(n.calidad, n.alto, n.fps) });
  };
  const modo = !encendida ? 'apagado' : a.automatico.activo ? 'auto' : 'manual';
  const elegirModo = (m: string) => cambiar({ ...a, captura: { ...a.captura, encendida: m !== 'apagado' }, automatico: { ...a.automatico, activo: m === 'apagado' ? a.automatico.activo : m === 'auto' } });
  const usado = clips.reduce((s, c) => s + c.bytes, 0) / 1e6;

  return (
    <main class="ajustes">
      <nav aria-label="Ajustes">
        {SECCIONES.map((s) => <button key={s} aria-pressed={s === seccion} onClick={() => setSeccion(s)}>{s}</button>)}
      </nav>
      <div class="col">
        <h1>{seccion}</h1>
        {seccion === 'Captura' && (
          <>
            <div class="modos" role="group" aria-label="Modo de captura">
              {[
                ['apagado', 'Apagado', 'No graba nada ni ocupa memoria.'],
                ['manual', 'Manual', `Presiona ${a.atajos.guardar} y se guarda lo último que jugaste.`],
                ['auto', 'Automático y manual', 'Además guarda solo cuando algo bueno pasa. Tu atajo sigue funcionando.'],
              ].map(([id, t, n]) => <button key={id} class="borde" aria-pressed={modo === id} onClick={() => elegirModo(id)}><i />{t}<span class="sua">{n}</span></button>)}
            </div>
            {modo === 'auto' && (
              <div class="panel caja col">
                <strong>Guardar por su cuenta cuando</strong>
                <Casilla on={a.automatico.voz} poner={(voz) => auto({ voz })} titulo="Gritas, te ríes o celebras" nota={microfono ? 'Aprende tu volumen normal de voz.' : 'Necesita el micrófono, que está apagado.'} />
                <Casilla on={a.automatico.juego} poner={(juego) => auto({ juego })} titulo="El sonido del juego sube de golpe" nota="Puede guardar clips de más." />
                <label class="col" style={{ gap: 2 }}><strong>Sensibilidad</strong><Rango min={0} max={1} step={0.05} value={a.automatico.sensibilidad} onInput={(e) => auto({ sensibilidad: +e.currentTarget.value })} /><span class="pie"><span>Solo lo más fuerte</span><span>Casi todo</span></span></label>
              </div>
            )}
            <label class="col" style={{ gap: 6 }}>
              <strong>Memoria de la cinta: {tiempo(memoria)}</strong>
              <span class="sua">Vive en la RAM y no desgasta el disco. Si la cambias mientras juegas, la cinta empieza de nuevo.</span>
              <Rango min={30} max={300} step={30} value={memoria} onInput={(e) => { const m = +e.currentTarget.value; captura({ memoria: m, clip: Math.min(clip, m) }); }} />
            </label>
            <Opcion titulo="Resolución" nota="Nunca agranda la imagen: usa la del juego si es menor."><Grupo titulo="Resolución" valor={alto} valores={[[720, '720p'], [1080, '1080p'], [1440, '1440p']]} poner={(v) => video({ alto: v })} /></Opcion>
            <Opcion titulo="Fotogramas por segundo" nota="60 se ve fluido y pesa menos que 120."><Grupo titulo="Fotogramas por segundo" valor={fps} valores={[[30, '30'], [60, '60'], [120, '120']]} poner={(v) => video({ fps: v })} /></Opcion>
            <Opcion titulo="Calidad" nota="Alta alcanza para casi todos los juegos."><Grupo titulo="Calidad" valor={calidad} valores={CALIDADES.map((c) => [c, c])} poner={(v) => video({ calidad: v })} /></Opcion>
            <div class="panel caja"><Casilla on={microfono} poner={(v) => captura({ microfono: v })} titulo="Grabar el micrófono" nota="Queda en su propia pista: puedes silenciarlo después." /></div>
          </>
        )}
        {seccion === 'Edits automáticos' && (
          <>
            <div class="panel caja"><Casilla on={a.edicion.activa} poner={(activa) => edicion({ activa })} titulo="Editar al cerrar el juego" nota="Solo los clips automáticos. Nunca edita mientras juegas y el original no se toca." /></div>
            <Opcion titulo="Forma" nota="Vertical sirve para TikTok, Reels y Shorts."><Grupo<Formato> titulo="Forma" valor={a.edicion.formato} valores={[['completo', 'Completo'], ['vertical', 'Vertical'], ['cuadrado', 'Cuadrado']]} poner={(formato) => edicion({ formato })} /></Opcion>
            <div class="panel caja col">
              <Casilla on={a.edicion.camara_lenta} poner={(camara_lenta) => edicion({ camara_lenta })} titulo="Cámara lenta en la mejor jugada" nota="Va donde tu reacción fue más fuerte." />
              <Casilla on={a.edicion.acercar} poner={(acercar) => edicion({ acercar })} titulo="Acercar la imagen en cada reacción" nota="Un golpe corto de zoom." />
              <Casilla on={a.edicion.bajar_juego} poner={(bajar_juego) => edicion({ bajar_juego })} titulo="Bajar el juego cuando hablas" nota="Para que se entienda tu voz." />
            </div>
            <label class="col" style={{ gap: 6 }}><strong>Intensidad</strong><Rango min={0} max={1} step={0.05} value={a.edicion.intensidad} onInput={(e) => edicion({ intensidad: +e.currentTarget.value })} /><span class="pie"><span>Suave</span><span>Con todo</span></span></label>
          </>
        )}
        {seccion === 'Atajos' && (
          <>
            <p class="sua">Toca un atajo y presiona la tecla nueva. Escape cancela.</p>
            <Atajo titulo="Guardar clip" nota="Guarda lo último de la cinta." valor={a.atajos.guardar} otro={a.atajos.marcar} fabrica={FABRICA.guardar} poner={(guardar) => cambiar({ ...a, atajos: { ...a.atajos, guardar } })} />
            <Atajo titulo="Marcar momento" nota="Señala una jugada y la guarda completa." valor={a.atajos.marcar} otro={a.atajos.guardar} fabrica={FABRICA.marcar} poner={(marcar) => cambiar({ ...a, atajos: { ...a.atajos, marcar } })} />
          </>
        )}
        {seccion === 'Sonido' && (
          <>
            <label class="col" style={{ gap: 6 }}>
              <strong>Aviso al guardar: {a.sonido.aviso > 0 ? `${num(a.sonido.aviso * 100)} %` : 'apagado'}</strong>
              <span class="sua">Suena en cuanto el clip está a salvo, sin salir del juego. No queda grabado en tus clips.</span>
              <Rango min={0} max={1} step={0.05} value={a.sonido.aviso} onInput={(e) => cambiar({ ...a, sonido: { aviso: +e.currentTarget.value } })} />
            </label>
            <div><button class="borde" disabled={a.sonido.aviso === 0} onClick={probarAviso}>Escuchar</button></div>
          </>
        )}
        {seccion === 'Almacenamiento' && (
          <>
            <div><div class="cifra">{peso(usado)}</div><div class="sua">en {clips.length} {clips.length === 1 ? 'clip' : 'clips'}</div></div>
            <Opcion titulo="Carpeta de clips" nota={carpeta}><button class="borde" onClick={abrirCarpeta}>Abrir carpeta</button></Opcion>
            <p class="sua">Lo que eliminas pasa a la Papelera de Windows cuando sales de Clipazo.</p>
          </>
        )}
        {seccion === 'Apariencia' && (
          <>
            <strong>Tema</strong>
            <div class="fila temas">
              {[['negro', 'Negro'], ['grafito', 'Grafito'], ['claro', 'Claro']].map(([id, t]) => <button key={id} class="borde" aria-pressed={a.apariencia.tema === id} onClick={() => cambiar({ ...a, apariencia: { ...a.apariencia, tema: id } })}><span data-tema={id} data-acento={a.apariencia.acento}><i /><i /></span>{t}</button>)}
            </div>
            <strong>Color principal</strong>
            <div class="fila acentos">
              {[['brasa', 'Brasa'], ['ambar', 'Ámbar'], ['hielo', 'Hielo'], ['menta', 'Menta']].map(([id, t]) => <button key={id} class="borde" aria-pressed={a.apariencia.acento === id} onClick={() => cambiar({ ...a, apariencia: { ...a.apariencia, acento: id } })}><i data-acento={id} />{t}</button>)}
            </div>
          </>
        )}
      </div>
      <aside class="panel col">
        <h2>Lo que te cuesta</h2>
        <div><div class="cifra">{encendida ? peso(mbPorSegundo(mbps) * memoria) : '0 MB'}</div><div class="sua">de RAM para la cinta de {tiempo(memoria)}</div></div>
        <div><div class="cifra">{peso(mbPorSegundo(mbps) * clip)}</div><div class="sua">por cada clip de {tiempo(clip)}</div></div>
        {estado?.juego ? (
          <div><div class="cifra">{num(estado.cpu, 1)} %</div><div class="sua">del procesador mientras grabas {estado.juego}, con {peso(estado.ram_total_mb)} de RAM en total</div></div>
        ) : (
          <div class="sua">Cuando grabes, aquí verás cuánto procesador usa de verdad.</div>
        )}
        <div class="sua">Video a {mbps} Mbps. Lo comprime la tarjeta gráfica.</div>
      </aside>
    </main>
  );
}

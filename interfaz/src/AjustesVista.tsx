import type { ComponentChildren } from 'preact';
import { useState } from 'preact/hooks';
import { Avanzado } from './Avanzado';
import { Guia, Rango, Segmento as Grupo } from './Controles';
import { Creditos } from './Creditos';
import { Rendimiento } from './Rendimiento';
import { JuegosVista } from './JuegosVista';
import { AjustesMarca } from './Marcagua';
import type { Ajustes, Api, Clip, Estado, Formato } from './tipos';
import { type Calidad, CALIDADES, calidadDe, corto, mbpsDe, mbPorSegundo, num, peso, tiempo } from './util';

interface Props {
  ajustes: Ajustes;
  estado?: Estado;
  cambiar: (a: Ajustes) => void;
  clips: Clip[];
  inicio?: Awaited<ReturnType<Api['inicio']>>;
  abrirCarpeta: () => void;
  probarAviso: () => void;
  probarEnJuego: () => void;
}

const SECCIONES = ['Captura', 'Juegos', 'Compartir', 'Atajos', 'Avisos', 'Almacenamiento', 'Apariencia', 'Edits automáticos', 'Rendimiento', 'Avanzado', 'Créditos'] as const;
const FABRICA = { guardar: 'F8', marcar: 'F7' };

export function Casilla({ on, poner, titulo, nota }: { on: boolean; poner: (v: boolean) => void; titulo: string; nota: string }) {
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

export function AjustesVista({ ajustes: a, estado, cambiar, clips, inicio, abrirCarpeta, probarAviso, probarEnJuego }: Props) {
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
  const [altoPantalla, hz] = inicio?.pantalla ?? [0, 0];
  const usado = clips.reduce((s, c) => s + c.bytes, 0) / 1e6;

  return (
    <main class="ajustes">
      <nav aria-label="Ajustes">
        {SECCIONES.map((s) => <button key={s} aria-pressed={s === seccion} onClick={() => setSeccion(s)}>{s}</button>)}
        <Guia de={seccion} />
      </nav>
      <div class="col" key={seccion}>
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
                <Casilla on={a.automatico.voz} poner={(voz) => auto({ voz })} titulo="Gritas, te ríes o celebras" nota={!microfono ? 'Necesita el micrófono, que está apagado.' : estado?.voz != null && estado.voz < 1 ? `Todavía está conociendo tu voz: ${num(estado.voz * 100)} %. Habla unos segundos mientras juegas.` : 'Ya conoce tu voz: compara tu volumen y tu tono con lo normal en ti.'} />
                <Casilla on={a.automatico.juego} poner={(juego) => auto({ juego })} titulo="El juego suena mucho más fuerte" nota="Útil si juegas sin micrófono. Puede guardar clips de más." />
                <label class="col" style={{ gap: 2 }}><strong>Sensibilidad</strong><Rango min={0} max={1} step={0.05} value={a.automatico.sensibilidad} onInput={(e) => auto({ sensibilidad: +e.currentTarget.value })} /><span class="pie"><span>Solo lo más fuerte</span><span>Casi todo</span></span></label>
              </div>
            )}
            <label class="col" style={{ gap: 6 }}>
              <strong>Memoria de la cinta: {tiempo(memoria)}</strong>
              <span class="sua">Vive en la RAM y no desgasta el disco. Si la cambias mientras juegas, la cinta empieza de nuevo.</span>
              <Rango min={30} max={300} step={30} value={memoria} onInput={(e) => { const m = +e.currentTarget.value; captura({ memoria: m, clip: Math.min(clip, m) }); }} />
            </label>
            <Opcion titulo="Resolución" nota={`Nunca agranda la imagen: usa la del juego si es menor.${altoPantalla ? ` Tu pantalla es de ${altoPantalla}p.` : ''}`}><Grupo titulo="Resolución" valor={alto} valores={[[480, '480p'], [720, '720p'], [900, '900p'], [1080, '1080p'], [1440, '1440p'], [2160, '4K']]} poner={(v) => video({ alto: v })} /></Opcion>
            <Opcion titulo="Fotogramas por segundo" nota={hz && fps > hz + 1 ? `Tu pantalla va a ${hz} Hz: por encima de eso solo se repiten cuadros.` : `60 se ve fluido y pesa menos.${hz ? ` Tu pantalla llega a ${hz} Hz.` : ''}`}><Grupo titulo="Fotogramas por segundo" valor={fps} valores={[[30, '30'], [60, '60'], [90, '90'], [120, '120'], [144, '144'], [165, '165'], [240, '240']]} poner={(v) => video({ fps: v })} /></Opcion>
            <Opcion titulo="Calidad" nota="Alta alcanza para casi todos los juegos."><Grupo titulo="Calidad" valor={calidad} valores={CALIDADES.map((c) => [c, c])} poner={(v) => video({ calidad: v })} /></Opcion>
            <div class="panel caja"><Casilla on={microfono} poner={(v) => captura({ microfono: v })} titulo="Grabar el micrófono" nota="Queda en su propia pista: puedes silenciarlo después." /></div>
          </>
        )}
        {seccion === 'Juegos' && <JuegosVista captura={a.captura} estado={estado} cambiar={captura} />}
        {seccion === 'Compartir' && (
          <>
            <div class="panel caja"><Casilla on={a.compartir.copiar} poner={(copiar) => cambiar({ ...a, compartir: { ...a.compartir, copiar } })} titulo={`Copiar el clip al presionar ${a.atajos.guardar}`} nota="Guardas, cambias a tu chat y pegas con Ctrl+V. Reemplaza lo que tengas copiado." /></div>
            <Opcion titulo="Tu cuenta de Discord" nota={`El botón Discord deja cada clip por debajo de ese peso. ${a.marca.activa ? 'Con la marca de agua siempre lo exporta.' : 'Si ya cabe, lo copia tal cual.'}`}><Grupo titulo="Tu cuenta de Discord" valor={a.compartir.discord_mb} valores={[[20, 'Gratis, 20 MB'], [50, 'Basic, 50 MB'], [1000, 'Nitro, 1 GB']]} poner={(discord_mb) => cambiar({ ...a, compartir: { ...a.compartir, discord_mb } })} /></Opcion>
            <AjustesMarca marca={a.marca} poner={(marca) => cambiar({ ...a, marca })} />
            <p class="sua">Clipazo no sube nada por su cuenta: el clip queda en tu portapapeles y tú decides dónde pegarlo.</p>
          </>
        )}
        {seccion === 'Rendimiento' && <Rendimiento estado={estado} />}
        {seccion === 'Avanzado' && <Avanzado captura={a.captura} estado={estado} cambiar={captura} />}
        {seccion === 'Créditos' && <Creditos version={inicio?.version ?? ''} />}
        {seccion === 'Edits automáticos' && (
          <>
            <div class="panel caja"><Casilla on={a.edicion.activa} poner={(activa) => edicion({ activa })} titulo="Editar al cerrar el juego" nota="Solo los clips automáticos. Espera a que no haya ningún juego abierto y el original no se toca." /></div>
            <Opcion titulo="Forma" nota="Vertical sirve para TikTok, Reels y Shorts."><Grupo<Formato> titulo="Forma" valor={a.edicion.formato} valores={[['completo', 'Completo'], ['vertical', 'Vertical'], ['cuadrado', 'Cuadrado']]} poner={(formato) => edicion({ formato })} /></Opcion>
            <div class="panel caja col">
              <Casilla on={a.edicion.camara_lenta} poner={(camara_lenta) => edicion({ camara_lenta })} titulo="Cámara lenta en la mejor jugada" nota="Va donde tu reacción fue más fuerte." />
              <Casilla on={a.edicion.acercar} poner={(acercar) => edicion({ acercar })} titulo="Acercar la imagen en cada reacción" nota="Un golpe corto de zoom con un grito, unos rebotes con una risa." />
              <Casilla on={a.edicion.emojis} poner={(emojis) => edicion({ emojis })} titulo="Poner el emoji de cada reacción" nota="Aparece un momento sobre el video: 😱 😂 🥳 🤯" />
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
        {seccion === 'Avisos' && (
          <>
            <div class="panel caja"><Casilla on={a.en_juego.aviso} poner={(aviso) => cambiar({ ...a, en_juego: { ...a.en_juego, aviso } })} titulo="Avisar sobre el juego" nota="Un letrero de dos segundos confirma que el clip ya está guardado. No sale en tus clips ni recibe clics." /></div>
            {a.en_juego.aviso && (
              <Opcion titulo="Dónde aparece" nota="Siempre arriba, por debajo del marcador."><div class="fila"><Grupo titulo="Dónde aparece" valor={a.en_juego.lugar} valores={[['izquierda', 'Izquierda'], ['centro', 'Centro'], ['derecha', 'Derecha']]} poner={(lugar) => cambiar({ ...a, en_juego: { ...a.en_juego, lugar } })} /><button class="borde" onClick={probarEnJuego}>Ver</button></div></Opcion>
            )}
            <label class="col" style={{ gap: 6 }}>
              <strong>Sonido al guardar: {a.sonido.aviso > 0 ? `${num(a.sonido.aviso * 100)} %` : 'apagado'}</strong>
              <span class="sua">Suena en cuanto el clip está a salvo, sin salir del juego. No queda grabado en tus clips.</span>
              <Rango min={0} max={1} step={0.05} value={a.sonido.aviso} onInput={(e) => cambiar({ ...a, sonido: { aviso: +e.currentTarget.value } })} />
            </label>
            <div><button class="borde" disabled={a.sonido.aviso === 0} onClick={probarAviso}>Escuchar</button></div>
          </>
        )}
        {seccion === 'Almacenamiento' && (
          <>
            <div><div class="cifra">{peso(usado)}</div><div class="sua">en {clips.length} {clips.length === 1 ? 'clip' : 'clips'}</div></div>
            <Opcion titulo="Carpeta de clips" nota={inicio?.carpeta ?? ''}><button class="borde" onClick={abrirCarpeta}>Abrir carpeta</button></Opcion>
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
        <div><div class="cifra">{encendida ? peso(mbPorSegundo(mbps) * memoria) : '0 MB'}</div><div class="sua">de RAM para la cinta de {tiempo(memoria)}. En un menú pesa menos; en plena acción, hasta la mitad más.</div></div>
        <div><div class="cifra">{peso(mbPorSegundo(mbps) * clip)}</div><div class="sua">por cada clip de {tiempo(clip)}</div></div>
        {estado?.juego ? (
          <div><div class="cifra">{num(estado.cpu, 1)} %</div><div class="sua">del procesador mientras grabas {estado.juego}, con {peso(estado.ram_total_mb)} de RAM en total</div></div>
        ) : (
          <div class="sua">Cuando grabes, aquí verás cuánto procesador usa de verdad.</div>
        )}
        <div class="sua">Video a {mbps} Mbps. Lo comprime {(estado?.codificador || a.captura.grafica).toLowerCase() === 'procesador' ? 'tu procesador' : estado?.codificador ? `la ${corto(estado.codificador)}` : 'la tarjeta gráfica'}.</div>
      </aside>
    </main>
  );
}

import type { RefObject } from 'preact';
import { useEffect, useRef, useState } from 'preact/hooks';
import { aparecer } from './efectos';
import { miniatura, yaHecha } from './miniaturas';
import type { Clip } from './tipos';

/** La imagen de un clip. Se saca del video solo si `raiz` llega a verse. */
export function useFoto(c: Clip, raiz: RefObject<Element | null>) {
  const [src, setSrc] = useState(() => yaHecha(c));
  useEffect(() => {
    if (src) return;
    let vivo = true;
    const o = new IntersectionObserver(([e]) => {
      if (!e.isIntersecting) return;
      o.disconnect();
      miniatura(c).then((s) => vivo && setSrc(s)).catch(() => {});
    }, { rootMargin: '300px' });
    o.observe(raiz.current!);
    return () => {
      vivo = false;
      o.disconnect();
    };
  }, [src]);
  return src;
}

export function Foto({ clip, clase = '' }: { clip: Clip; clase?: string }) {
  const caja = useRef<HTMLSpanElement>(null);
  const src = useFoto(clip, caja);
  return <span class={`foto ${clase}`} ref={caja}>{src && <img src={src} alt="" decoding="async" onLoad={(e) => aparecer(e.currentTarget)} />}</span>;
}

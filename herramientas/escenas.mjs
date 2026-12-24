// Dibuja partidas de cuatro juegos que no existen, para mostrar Clipazo sin usar imágenes de nadie.
// `node herramientas/escenas.mjs` deja los videos en interfaz/muestras. Necesita ffmpeg.
import { execFileSync, spawn } from 'node:child_process';
import { mkdirSync, rmSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { abrir } from './navegador.mjs';

const DESTINO = fileURLToPath(new URL('../interfaz/muestras/', import.meta.url));
const [FPS, SEGUNDOS] = [30, 15];
const COMUN = `#version 300 es
precision highp float; out vec4 o; uniform float t; uniform vec2 r;
mat2 rot(float a){float c=cos(a),s=sin(a);return mat2(c,-s,s,c);}
float h1(float n){return fract(sin(n*127.1)*43758.5453);}
float h2(vec2 p){return fract(sin(dot(p,vec2(127.1,311.7)))*43758.5453);}
float ruido(vec2 p){vec2 i=floor(p),f=fract(p);f=f*f*(3.-2.*f);return mix(mix(h2(i),h2(i+vec2(1,0)),f.x),mix(h2(i+vec2(0,1)),h2(i+1.),f.x),f.y);}
float fbm(vec2 p){float a=0.,b=.5;for(int i=0;i<5;i++){a+=b*ruido(p);p=p*2.03+7.;b*=.5;}return a;}
float caja(vec3 p,vec3 b){vec3 q=abs(p)-b;return length(max(q,0.))+min(max(q.x,max(q.y,q.z)),0.);}
float capsula(vec3 p,float h,float g){p.y-=clamp(p.y,0.,h);return length(p)-g;}
`;
const MARCHA = (pasos, lejos) => `
vec3 normal(vec3 p){vec2 e=vec2(.004,0);return normalize(vec3(mapa(p+e.xyy).x-mapa(p-e.xyy).x,mapa(p+e.yxy).x-mapa(p-e.yxy).x,mapa(p+e.yyx).x-mapa(p-e.yyx).x));}
vec3 marcha(vec3 ro,vec3 rd,out vec3 luz){float d=0.;vec2 m=vec2(0);luz=vec3(0);for(int i=0;i<${pasos};i++){m=mapa(ro+rd*d);luz+=brillo(ro+rd*d,m);if(m.x<.002*d||d>${lejos}.)break;d+=m.x*.85;}return vec3(d,m.y,0);}
`;
const ESCENAS = {
  // Disparos en una nave: pasillo con luces rojas y violetas.
  rift: `
vec3 rival(int i){float f=float(i);float k=floor((t+f*1.7)/5.1);float z=t*3.2+5.+f*3.2;return vec3(sin(t*1.3+f*2.4+k)*1.7,-1.35,z);}
float vivo(int i){return step(fract((t+float(i)*1.7)/5.1),.72);}
vec2 mapa(vec3 p){
 float d=min(3.-abs(p.x),1.5+p.y);d=min(d,2.3-p.y);vec3 q=p;q.z=mod(q.z,5.)-2.5;q.x=abs(q.x)-2.9;d=min(d,caja(q,vec3(.42,3.,.45)));
 vec3 c=p;float id=floor(c.z/7.5);c.z=mod(c.z,7.5)-3.75;c.x-=(h1(id)-.5)*3.6;c.y+=1.1;d=min(d,caja(c,vec3(.55,.42,.5))-.03);
 vec2 m=vec2(d,1.);vec3 l=p;l.x=abs(l.x)-2.52;l.y-=1.55;float a=length(l.xy)-.035;if(a<m.x)m=vec2(a,2.);
 for(int i=0;i<3;i++){if(vivo(i)<.5)continue;vec3 e=p-rival(i);float b=capsula(e-vec3(0,.35,0),.62,.25);b=min(b,length(e-vec3(0,1.42,0))-.17);b=min(b,capsula((e-vec3(-.13,0,0)),.4,.1));b=min(b,capsula((e-vec3(.13,0,0)),.4,.1));b=min(b,caja(e-vec3(-.1,.88,-.4),vec3(.05,.06,.34)));if(b<m.x)m=vec2(b,3.);}
 return m;}
vec3 brillo(vec3 p,vec2 m){vec3 l=p;float s=sign(l.x);l.x=abs(l.x)-2.52;l.y-=1.55;return mix(vec3(.55,.12,1.),vec3(1.,.16,.2),step(0.,s))*.0045/(.012+dot(l.xy,l.xy));}
${MARCHA(90, 45)}
void main(){vec2 u=(gl_FragCoord.xy*2.-r)/r.y;vec3 ro=vec3(sin(t*.7)*.55,-.05+abs(sin(t*5.))*.035,t*3.2),rd=normalize(vec3(u.x,u.y,1.5));rd.xz*=rot(sin(t*.55)*.13);rd.yz*=rot(sin(t*.8)*.03);
 vec3 l,h=marcha(ro,rd,l),p=ro+rd*h.x,c=vec3(0);if(h.x<45.){vec3 n=normal(p);vec3 rojo=vec3(1.,.2,.22),vio=vec3(.5,.18,1.);float a=max(dot(n,normalize(vec3(2.5,1.5,p.z)-vec3(p.x,p.y,p.z))),0.),b=max(dot(n,normalize(vec3(-2.5,1.5,p.z)-p)),0.);
 vec3 base=vec3(.17,.17,.22)*(.6+.5*fbm(p.xz*3.+p.y));if(p.y<-1.45){vec2 g=abs(fract(p.xz*.8)-.5);base*=.55+.7*smoothstep(.49,.46,max(g.x,g.y));}
 c=base*(rojo*a*2.6+vio*b*2.6+.12);if(h.y==2.)c=p.x>0.?rojo*3.:vio*3.;if(h.y==3.){float bor=pow(1.-max(dot(n,-rd),0.),2.);c=vec3(.05,.04,.07)+vec3(1.,.45,.25)*bor*2.2+rojo*a*.35;}
 c+=pow(max(dot(reflect(rd,n),normalize(vec3(sign(p.x)*2.5,1.5,p.z+2.)-p)),0.),24.)*rojo*.5;}
 c=mix(c,vec3(.09,.025,.08),1.-exp(-h.x*.045));c+=l*.55;
 for(int i=0;i<3;i++){float f=fract((t+float(i)*1.7)/5.1);if(f>.72&&f<.86){vec3 e=rival(i)+vec3(0,.8,0)-ro;float k=(f-.72)/.14;float d=length(cross(rd,e));c+=vec3(1.,.42,.15)*.05*(1.-k)/(.004+pow(abs(d-k*1.1),2.))*.1;for(int j=0;j<9;j++){vec3 s=e+normalize(vec3(h1(float(j)+.1)-.5,h1(float(j)+.4)-.3,h1(float(j)+.7)-.5))*k*1.9;c+=vec3(1.,.6,.25)*(1.-k)*.0006/(.00008+dot(cross(rd,s),cross(rd,s)));}}}
 float tiro=step(.6,fract((t)/5.1))*step(fract(t/5.1),.72)*step(.5,fract(t*8.));vec2 g=u-vec2(.62,-.42);
 // El arma
 vec2 w=u-vec2(.95,-.86+abs(sin(t*5.))*.012);w*=rot(-.5);float ar=max(abs(w.x)-.1,abs(w.y)-.52);ar=min(ar,max(abs(w.x+.01)-.045,abs(w.y-.3)-.4));if(ar<0.)c=mix(vec3(.05,.05,.075),vec3(.9,.2,.24),smoothstep(-.02,0.,ar))*(.7+.5*w.y);if(abs(w.x)<.014&&abs(w.y-.12)<.26)c=vec3(1.,.4,.25)*1.4;
 c+=vec3(1.,.6,.25)*tiro*.02/(.01+dot(g,g))*.6;o=vec4(pow(c/(1.+c*.5),vec3(.72)),1);}`,
  // Una isla al atardecer desde el aire.
  isla: `
float alto(vec2 p){float d=length(p-vec2(0,34.));float b=fbm(p*.11);return (b*9.-1.)*smoothstep(38.,8.,d)+2.6*pow(fbm(p*.2+4.),2.)-1.3+5.5*exp(-pow(length(p-vec2(5,42))*.12,2.));}
vec2 mapa(vec3 p){float a=alto(p.xz);vec2 m=vec2((p.y-a)*.55,1.);if(p.y<a+2.5&&p.y>.4){vec2 id=floor(p.xz/1.9);vec2 k=vec2(h2(id),h2(id+9.))*.8-.4;vec2 c=(id+.5+k*.8)*1.9;float g=alto(c);if(g>.75&&g<5.2&&h2(id+3.)>.42){float e=.8+h2(id+5.);vec3 q=p-vec3(c.x,g,c.y);float s=max(length(q.xz)*.86-(1.25*e-q.y)*.34,-q.y)*.75;if(s<m.x)m=vec2(s,2.);}else m.x=min(m.x,.6);}return m;}
vec3 brillo(vec3 p,vec2 m){return vec3(0);}
${MARCHA(130, 95)}
vec3 cielo(vec3 d){vec3 s=normalize(vec3(-.45,.16,1.));float k=max(dot(d,s),0.);vec3 c=mix(vec3(1.,.55,.32),vec3(.16,.36,.72),pow(clamp(d.y*1.7+.12,0.,1.),.55));c+=vec3(1.,.75,.4)*(pow(k,380.)*3.+pow(k,14.)*.35);if(d.y>.02){float n=fbm(d.xz/d.y*.75+t*.03);c=mix(c,vec3(1.,.78,.66),smoothstep(.5,.78,n)*.75*smoothstep(.02,.16,d.y));}return c;}
void main(){vec2 u=(gl_FragCoord.xy*2.-r)/r.y;float k=t*.09;vec3 ro=vec3(sin(k)*17.,9.8+sin(t*.4)*.6,t*.75-9.),rd=normalize(vec3(u.x,u.y-.21,1.55));rd.xz*=rot(sin(k)*.42);rd.xy*=rot(sin(t*.5)*.05);
 vec3 l,h=marcha(ro,rd,l),s=normalize(vec3(-.45,.3,.8)),c=cielo(rd);float agua=-ro.y/rd.y;if(rd.y<0.&&(agua<h.x||h.x>95.)){vec3 p=ro+rd*agua;float n=fbm(p.xz*1.4+t*.5);vec3 nn=normalize(vec3((n-.5)*.22,1.,(fbm(p.zx*1.4-t*.4)-.5)*.22));vec3 e=reflect(rd,nn);e.y=abs(e.y);float f=pow(1.-max(dot(nn,-rd),0.),3.);float o1=alto(p.xz);vec3 ag=mix(vec3(.02,.2,.32),vec3(.1,.66,.66),smoothstep(-1.6,.1,o1));c=mix(ag,cielo(e),.18+f*.65);c+=smoothstep(-.3,-.02,o1+sin(t*1.5+n*5.)*.07)*.55;c=mix(c,vec3(1.,.62,.45),1.-exp(-agua*.0085));}
 else if(h.x<95.){vec3 p=ro+rd*h.x,n=normal(p);vec3 b=h.y==2.?mix(vec3(.05,.2,.13),vec3(.2,.42,.16),h2(floor(p.xz/1.9))):mix(vec3(.95,.78,.5),mix(vec3(.3,.5,.18),vec3(.5,.42,.4),smoothstep(.75,.55,n.y)+smoothstep(4.8,6.4,p.y)),smoothstep(.45,.95,p.y));float d=max(dot(n,s),0.);c=b*(vec3(1.,.72,.45)*d*1.75+vec3(.32,.42,.62)*(.5+.5*n.y));c=mix(c,vec3(1.,.62,.45),1.-exp(-h.x*.0085));}
 // Alas del planeador
 vec2 w=u-vec2(0,-.42+sin(t*.8)*.02);w*=rot(-sin(t*.5)*.18);float a=max(abs(w.x)-.36,abs(w.y+.0-abs(w.x)*-.16)-.045*(1.15-abs(w.x)*2.4));float f=max(abs(w.x)-.03,abs(w.y+.02)-.11);if(min(a,f)<0.)c=mix(vec3(.95,.97,1.),vec3(1.,.46,.16),step(.2,abs(w.x)))*(.62+w.y*4.);
 o=vec4(pow(c/(1.+c*.24),vec3(.86)),1);}`,
  // Carrera nocturna entre rascacielos.
  neon: `
float curva(float z){return sin(z*.018)*7.+sin(z*.041)*2.2;}
vec2 mapa(vec3 p){p.x-=curva(p.z);vec2 m=vec2(p.y,1.);vec3 q=p;float id=floor(q.z/9.);float l=sign(q.x);q.z=mod(q.z,9.)-4.5;q.x=abs(q.x)-11.-h1(id+l*7.)*2.5;float a=5.+h1(id*1.7+l)*17.;float d=caja(q-vec3(0,a*.5,0),vec3(3.4,a*.5,3.4));if(d<m.x)m=vec2(d*.8,2.);vec3 b=p;b.x=abs(b.x)-5.6;b.y-=.35;d=caja(b,vec3(.12,.12,99999.));if(d<m.x)m=vec2(d,3.);vec3 k=p;k.z=mod(k.z,54.)-27.;d=max(abs(length(k.xy)-7.)-.16,abs(k.z)-.3);if(d<m.x)m=vec2(d,4.);return m;}
vec3 brillo(vec3 p,vec2 m){float x=p.x-curva(p.z);vec3 c=x>0.?vec3(1.,.12,.65):vec3(.05,.75,1.);vec2 d=vec2(abs(x)-5.6,p.y-.35);vec3 z=p;z.x=x;z.z=mod(z.z,54.)-27.;float a=length(vec2(length(z.xy)-7.,z.z));return c*.004/(.03+dot(d,d))+vec3(1.,.55,.1)*.004/(.06+a*a);}
${MARCHA(120, 170)}
vec3 pinta(vec3 ro,vec3 rd,out vec3 l,out vec3 h){h=marcha(ro,rd,l);vec3 c=mix(vec3(.42,.08,.36),vec3(.025,.02,.09),smoothstep(-.02,.4,rd.y));vec2 s=rd.xy-vec2(.0,.13);float d=length(s);if(rd.z>0.&&d<.23&&(s.y>-.02||fract(s.y*34.)>.42))c=mix(vec3(1.,.2,.5),vec3(1.,.78,.25),(s.y+.23)/.46);c+=vec3(1.,.25,.5)*.012/(.03+d*d)*.35;
 if(h.x<170.){vec3 p=ro+rd*h.x;float x=p.x-curva(p.z);vec3 e=vec3(0);if(h.y==1.){e=vec3(.022,.02,.045);if(abs(x)<5.6){float li=smoothstep(.09,.04,abs(abs(x)-1.85))*step(.45,fract(p.z*.16));e+=li*vec3(.95,.9,1.)*.8;}else{vec2 g=abs(fract(vec2(x,p.z)*.35)-.5);e+=smoothstep(.46,.5,max(g.x,g.y))*vec3(.35,.08,.8);}}
  if(h.y==2.){vec3 n=normal(p);vec2 v=abs(n.x)>.5?p.zy:vec2(x,p.y);vec2 i=floor(v*vec2(1.1,1.4));vec2 f=fract(v*vec2(1.1,1.4));float on=step(.52,h2(i+floor(p.z/9.)*3.));e=vec3(.02,.018,.05)+on*step(.2,f.x)*step(.28,f.y)*mix(vec3(.1,.7,1.),vec3(1.,.25,.7),h2(vec2(floor(p.z/9.),sign(x))))*.75;}
  if(h.y==3.)e=x>0.?vec3(1.,.2,.7)*2.:vec3(.1,.8,1.)*2.;if(h.y==4.)e=vec3(1.,.6,.15)*2.;c=mix(c,e,exp(-h.x*.012));}
 return c+l*.6;}
float cc(vec2 p,vec2 b,float g){vec2 q=abs(p)-b+g;return length(max(q,0.))+min(max(q.x,q.y),0.)-g;}
void main(){vec2 u=(gl_FragCoord.xy*2.-r)/r.y;float z=t*26.;vec3 ro=vec3(curva(z)+sin(t*.6)*1.4,2.05,z);float g=(curva(z+9.)-curva(z))/9.;vec3 rd=normalize(vec3(u.x,u.y-.12,1.5));rd.xy*=rot(g*.16);rd.xz*=rot(-g*.8);
 vec3 l,h,c=pinta(ro,rd,l,h);if(h.y==1.&&h.x<90.){vec3 p=ro+rd*h.x;vec3 l2,h3;vec3 n=normalize(vec3((ruido(p.xz*2.)-.5)*.05,1.,0));vec3 e=pinta(p+n*.05,reflect(rd,n),l2,h3);c+=e*.32;}
 // El carro
 vec2 w=u-vec2(sin(t*.6)*-.1,-.56);w*=rot(-g*.35);float s=cc(w+vec2(0,.2),vec2(.4,.045),.03);if(s<.05)c*=smoothstep(0.,.05,s)*.8+.2;float b=cc(w,vec2(.36+w.y*-.12,.12),.05),te=cc(w-vec2(0,.13),vec2(.22-w.y*.3,.085),.05),al=cc(w-vec2(0,.12),vec2(.39,.016),.01),ru=min(cc(w+vec2(.28,.13),vec2(.07,.08),.02),cc(w+vec2(-.28,.13),vec2(.07,.08),.02));
 if(ru<0.)c=vec3(.01);if(te<0.)c=mix(vec3(.04,.05,.12),vec3(.5,.25,.6),smoothstep(-.1,.0,-abs(w.y-.17)));if(b<0.)c=mix(vec3(.1,.02,.12),vec3(.95,.12,.42),smoothstep(-.12,.13,w.y))+pow(max(0.,1.-abs(w.y-.07)*26.),2.)*.5;if(al<0.)c=vec3(.06,.03,.1)+smoothstep(-.012,0.,al)*vec3(.3,.8,1.);
 float f=cc(vec2(abs(w.x)-.24,w.y-.015),vec2(.09,.016),.012);if(f<0.)c=vec3(1.7,.25,.2);c+=vec3(1.,.1,.12)*.0022/(.006+max(f,0.)*max(f,0.)*3.)*.4;c+=vec3(.2,.7,1.)*.0016/(.003+pow(length((w-vec2(0,-.1))*vec2(.5,1.)),2.))*(.8+.4*sin(t*60.));
 o=vec4(pow(c/(1.+c*.35),vec3(.8)),1);}`,
  // Una cripta con antorchas y su guardián.
  cripta: `
vec3 jefe(){return vec3(sin(t*.7)*.9,-1.7+abs(sin(t*1.4))*.12,t*.55+9.5+sin(t*.5)*1.4);}
vec2 mapa(vec3 p){float s=fbm(p.xz*1.6)*.12;float d=p.y+1.8-s;d=min(d,5.2-abs(p.x)+.1*ruido(p.yz*2.));float bo=5.-length(vec2(p.x,p.y-.2)*vec2(.9,1.));d=min(d,bo);vec3 q=p;q.z=mod(q.z,6.)-3.;q.x=abs(q.x)-3.4;float c=length(q.xz)-.42-.05*cos(atan(q.z,q.x)*8.);c=min(c,caja(q+vec3(0,1.6,0),vec3(.66,.24,.66)));c=min(c,caja(q-vec3(0,2.4,0),vec3(.7,.26,.7)));d=min(d,c);float ar=max(abs(length(vec2(p.x,p.y-1.9)*vec2(1.,1.2))-3.3)-.22,abs(q.z)-.4);if(p.y>1.9)d=min(d,ar);vec2 m=vec2(d*.9,1.);
 vec3 e=p-jefe();float k=sin(t*2.8);float b=capsula(e-vec3(0,1.2,0),.95,.52);b=min(b,length((e-vec3(0,2.75,-.05))*vec3(1.,.9,1.))-.33);vec3 br=e;br.x=abs(br.x);b=min(b,length(br-vec3(.72,2.05,0))-.36);vec3 a=br-vec3(.85,1.95,0);a.yz*=rot(.5+k*.28);a.y+=1.;b=min(b,capsula(a,.95,.17));b=min(b,capsula(br-vec3(.27,.1,0),1.,.22));vec3 cu=br-vec3(.26,2.98,0);cu.xy*=rot(.65);b=min(b,max(length(cu.xz)-.11*(1.-cu.y*1.5),abs(cu.y-.25)-.3));if(b<m.x)m=vec2(b*.8,2.);
 vec3 w=e-vec3(-1.05,1.05,-.55);w.yz*=rot(1.1+k*.35);b=caja(w-vec3(0,1.1,0),vec3(.11*(1.-w.y*.28),1.25,.025));if(b<m.x)m=vec2(b*.8,3.);return m;}
vec3 brillo(vec3 p,vec2 m){vec3 q=p;float id=floor(q.z/6.);q.z=mod(q.z,6.)-3.;q.x=abs(q.x)-2.72;q.y-=.55+.05*sin(t*13.+id);float f=.8+.2*sin(t*11.+id*4.);vec3 e=p-jefe();e.x=abs(e.x)-.12;e-=vec3(0,2.79,-.33);return vec3(1.,.42,.1)*f*.006/(.015+dot(q*vec3(1.,.6,1.),q*vec3(1.,.6,1.)))+vec3(.15,1.,.55)*.0011/(.0016+dot(e,e));}
${MARCHA(110, 50)}
void main(){vec2 u=(gl_FragCoord.xy*2.-r)/r.y;vec3 ro=vec3(sin(t*.4)*.8,.0+abs(sin(t*2.2))*.03,t*.55),rd=normalize(vec3(u,1.45));rd.xz*=rot(sin(t*.4)*.1);vec3 l,h=marcha(ro,rd,l),p=ro+rd*h.x,c=vec3(0);if(h.x<50.){vec3 n=normal(p);vec3 b=vec3(.3,.29,.3)*(.45+.9*fbm(p.xz*2.+p.y*2.6));if(h.y==1.&&abs(n.y)<.6){vec2 v=vec2(p.z+floor(p.y*1.7)*.5,p.y*1.7);vec2 f=abs(fract(v)-.5);b*=.45+.6*smoothstep(.49,.43,max(f.x,f.y));}if(h.y==2.)b=vec3(.1,.11,.13);if(h.y==3.)b=vec3(.4,.5,.52);
 for(int i=-1;i<4;i++){float z=(floor(ro.z/6.)+float(i))*6.+3.;for(int s=-1;s<2;s+=2){vec3 a=vec3(float(s)*2.65,.6,z)-p;float d2=dot(a,a);float f=.85+.15*sin(t*11.+floor(z/6.)*4.);c+=b*vec3(1.,.42,.13)*max(dot(n,normalize(a)),0.)*9.*f/(1.+d2*1.3);if(h.y>=2.)c+=vec3(1.,.5,.2)*pow(max(dot(reflect(rd,n),normalize(a)),0.),12.)*2.2/(1.+d2*.3);}}
 vec3 a=ro+vec3(0,.6,.5)-p;c+=b*vec3(.25,.6,.62)*max(dot(n,normalize(a)),0.)*2./(1.+dot(a,a)*.09);c+=h.y==2.?vec3(.1,.8,.5)*pow(1.-max(dot(n,-rd),0.),3.)*.5:vec3(0);}
 c=mix(c,vec3(.015,.045,.05),1.-exp(-h.x*.05));c+=l*.5;c+=vec3(1.,.5,.15)*smoothstep(.988,1.,ruido(u*42.+vec2(t*.8,-t*2.4)))*.9;
 vec2 w=u-vec2(.8,-.72);w*=rot(-.42+sin(t*2.8)*.1);float e=max(abs(w.x)-.05*smoothstep(1.05,.75,w.y),abs(w.y-.45)-.6);if(e<0.)c=mix(vec3(.3,.42,.45),vec3(.85,1.,.95),smoothstep(.03,0.,abs(w.x)))*(.35+w.y*.5)+vec3(1.,.4,.1)*.12;if(max(abs(w.x)-.19,abs(w.y+.13)-.028)<0.)c=vec3(.5,.32,.1);
 o=vec4(pow(c/(1.+c*.45),vec3(.72)),1);}`,
};

const HUD = `
const N=(x,t,a,b)=>t%x>a&&t%x<b;
const texto=(s,x,y,t=26,c='#fff',al='left',p=700)=>{g.font=p+' '+t+'px Bahnschrift, "Segoe UI", sans-serif';g.textAlign=al;g.shadowColor='#000a';g.shadowBlur=8;g.fillStyle=c;g.fillText(s,x,y);g.shadowBlur=0};
const barra=(x,y,w,h,v,c)=>{g.fillStyle='#0008';g.fillRect(x,y,w,h);g.fillStyle=c;g.fillRect(x+2,y+2,(w-4)*v,h-4)};
const HUD={
 rift(t){g.strokeStyle='#fff';g.lineWidth=2.5;const a=N(5.1,t,3,3.7)?13:7;for(const[x,y]of[[1,0],[-1,0],[0,1],[0,-1]]){g.beginPath();g.moveTo(640+x*a,360+y*a);g.lineTo(640+x*(a+9),360+y*(a+9));g.stroke()}
  texto('8',560,52,38,'#7de0ff','right');texto('1:'+String(24-Math.floor(t)).padStart(2,'0'),640,50,30,'#fff','center');texto('7',720,52,38,'#ff5b66','left');texto('100',70,672,44);barra(70,684,150,8,1,'#7de0ff');texto(String(25-Math.floor(t*2)%18),1180,672,44,'#fff','right');texto('/ 75',1190,672,22,'#ffffffa0');
  if(N(5.1,t,3.7,5.1)){texto('Kira_09  ⟶  Volt',1210,60,20,'#ffd2c4','right');texto('ELIMINADO',640,470,28,'#ff7a45','center')}},
 isla(t){texto('23',1170,56,32);texto('jugadores',1158,54,17,'#ffffffb0','right');barra(60,650,240,14,1,'#58c7ff');barra(60,670,240,14,.86,'#7ce36b');texto('N',640,40,20,'#fff','center');g.strokeStyle='#ffffff80';g.beginPath();g.moveTo(440,52);g.lineTo(840,52);g.stroke();for(let i=0;i<5;i++){g.strokeStyle=i==1?'#fff':'#ffffff55';g.lineWidth=2;g.fillStyle='#0006';g.fillRect(930+i*60,632,52,52);g.strokeRect(930+i*60,632,52,52)}if(N(15,t,8,11.5))texto('¡Zona segura!',640,150,34,'#fff','center')},
 neon(t){texto('2.º',60,84,56);texto('/ 8',150,82,24,'#ffffffa0');texto('VUELTA 3/3',1220,58,24,'#fff','right');texto('1:4'+Math.floor(t/1.6)+','+String(Math.floor(t*100)%100).padStart(2,'0'),1220,92,26,'#ffd23f','right');const v=286+Math.round(Math.sin(t*1.3)*17);texto(String(v),1170,660,62,'#fff','right');texto('km/h',1180,660,20,'#ffffffb0');barra(980,676,240,12,.5+.4*Math.sin(t*.7)**2,'#ff3fa8');if(N(7.5,t,4,6))texto('NITRO',640,180,46,'#5fe1ff','center')},
 cripta(t){barra(60,46,300,16,.62,'#d6323f');barra(60,68,230,12,.55+.4*Math.sin(t)**2,'#5cc06a');texto('El Guardián de Ceniza',640,632,24,'#f1e3c8','center',600);barra(330,646,620,14,Math.max(.12,.6-t*.032),'#c8412f');if(N(5,t,2,2.8))texto('−'+(312+Math.floor(t)*9),710,250,36,'#ffd23f','center')},
};`;

const pagina = `<body style="margin:0"><script>
const gl=new OffscreenCanvas(1280,720).getContext('webgl2',{preserveDrawingBuffer:true,powerPreference:'high-performance'}),lienzo=new OffscreenCanvas(1280,720),g=lienzo.getContext('2d');${HUD}
let p,quien;
function preparar(n,fs){quien=n;const s=(k,c)=>{const x=gl.createShader(k);gl.shaderSource(x,c);gl.compileShader(x);if(!gl.getShaderParameter(x,gl.COMPILE_STATUS))throw Error(n+': '+gl.getShaderInfoLog(x));gl.attachShader(p,x)};p=gl.createProgram();s(gl.VERTEX_SHADER,'#version 300 es\\nvoid main(){gl_Position=vec4(vec2(gl_VertexID<<1&2,gl_VertexID&2)*2.-1.,0,1);}');s(gl.FRAGMENT_SHADER,fs);gl.linkProgram(p);gl.useProgram(p);gl.uniform2f(gl.getUniformLocation(p,'r'),1280,720)}
async function cuadro(t){gl.uniform1f(gl.getUniformLocation(p,'t'),t);gl.drawArrays(gl.TRIANGLES,0,3);g.drawImage(gl.canvas,0,0);HUD[quien](t);const b=new Uint8Array(await(await lienzo.convertToBlob({type:'image/jpeg',quality:.94})).arrayBuffer());return b.toBase64?b.toBase64():btoa(b.reduce((a,x)=>a+String.fromCharCode(x),''))}
</script>`;

mkdirSync(DESTINO, { recursive: true });
const pedidas = process.argv.slice(2);
const n = await abrir(1280, 720);
try {
  await n.cdp('Page.navigate', { url: `data:text/html;charset=utf-8,${encodeURIComponent(pagina)}` });
  await n.js(`while (document.readyState !== 'complete') await new Promise((r) => setTimeout(r, 20));`);
  for (const [nombre, codigo] of Object.entries(ESCENAS)) {
    if (pedidas.length && !pedidas.includes(nombre)) continue;
    await n.js(`preparar(${JSON.stringify(nombre)}, ${JSON.stringify(COMUN + codigo)})`);
    const ff = spawn('ffmpeg', ['-hide_banner', '-loglevel', 'error', '-y', '-f', 'image2pipe', '-c:v', 'mjpeg', '-framerate', `${FPS}`, '-i', '-', '-c:v', 'libx264', '-preset', 'fast', '-crf', '20', '-pix_fmt', 'yuv420p', '-g', '30', '-movflags', '+faststart', `${DESTINO}${nombre}.media.mp4`], { stdio: ['pipe', 'inherit', 'inherit'] });
    for (let i = 0; i < FPS * SEGUNDOS; i++) ff.stdin.write(Buffer.from(await n.js(`return cuadro(${i / FPS})`), 'base64'));
    ff.stdin.end();
    await new Promise((bien, mal) => ff.on('exit', (c) => (c ? mal(new Error(`ffmpeg ${c}`)) : bien())));
    // Dos vueltas: los clips de muestra duran 30 segundos.
    const media = `${DESTINO}${nombre}.media.mp4`;
    execFileSync('ffmpeg', ['-loglevel', 'error', '-y', '-stream_loop', '1', '-i', media, '-c', 'copy', '-movflags', '+faststart', `${DESTINO}${nombre}.mp4`]);
    if (nombre === 'rift') execFileSync('ffmpeg', ['-loglevel', 'error', '-y', '-i', media, '-vf', 'crop=ih*9/16:ih,scale=720:1280', '-preset', 'fast', '-pix_fmt', 'yuv420p', `${DESTINO}vertical.mp4`]);
    rmSync(media);
    console.log(nombre);
  }
} finally {
  await n.cerrar();
}

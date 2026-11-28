//! Petits scripts injectés dans la page (le moteur n'en renvoie pas de résultat : tout l'état
//! est gardé par la page elle-même, dans `localStorage`).

/// Zappeur : survol en surbrillance, clic pour masquer l'élément, Échap pour quitter.
/// Les sélecteurs masqués sont gardés par site et réappliqués à chaque chargement.
pub const ZAPPER: &str = r#"(()=>{
if(window.__brzZap){window.__brzZap();return}
const K='__brz_zap',o=document.createElement('div');
o.style.cssText='position:fixed;pointer-events:none;z-index:2147483647;border:2px solid #0a84ff;background:rgba(10,132,255,.18);border-radius:4px;transition:all .05s';
document.documentElement.appendChild(o);
const sel=e=>{if(e.id)return'#'+CSS.escape(e.id);const p=[];while(e&&e.nodeType==1&&e!==document.body){let s=e.tagName.toLowerCase();const par=e.parentElement;if(par){const i=[...par.children].indexOf(e)+1;s+=':nth-child('+i+')'}p.unshift(s);e=par}return'body > '+p.join(' > ')};
const mv=ev=>{const e=ev.target;if(e===o)return;const r=e.getBoundingClientRect();o.style.cssText+=`;left:${r.left}px;top:${r.top}px;width:${r.width}px;height:${r.height}px`};
const stop=()=>{document.removeEventListener('mousemove',mv,true);document.removeEventListener('click',ck,true);document.removeEventListener('keydown',kd,true);o.remove();window.__brzZap=null};
const ck=ev=>{ev.preventDefault();ev.stopPropagation();const e=ev.target;if(e===o)return;const s=sel(e);let l=[];try{l=JSON.parse(localStorage.getItem(K)||'[]')}catch(_){}l.push(s);try{localStorage.setItem(K,JSON.stringify(l))}catch(_){}e.style.setProperty('display','none','important');stop()};
const kd=ev=>{if(ev.key==='Escape')stop()};
document.addEventListener('mousemove',mv,true);document.addEventListener('click',ck,true);document.addEventListener('keydown',kd,true);
window.__brzZap=stop;
})();"#;

/// Réapplique les éléments masqués avec le zappeur.
pub const APPLY_ZAPS: &str = r#"(()=>{try{const l=JSON.parse(localStorage.getItem('__brz_zap')||'[]');if(!l.length)return;const s=document.createElement('style');s.textContent=l.map(x=>x+'{display:none!important}').join('\n');(document.head||document.documentElement).appendChild(s)}catch(_){}})();"#;

/// Mode lecture : garde le texte principal, relancer pour revenir à la page.
pub const READER: &str = r#"(()=>{
if(window.__brzRead){document.documentElement.innerHTML=window.__brzRead;window.__brzRead=null;return}
const c=document.querySelector('article')||document.querySelector('main')||[...document.querySelectorAll('div,section')].sort((a,b)=>b.innerText.length-a.innerText.length)[0]||document.body;
window.__brzRead=document.documentElement.innerHTML;
const t=document.title,h=c.querySelector('h1')?'':'<h1>'+t.replace(/</g,'&lt;')+'</h1>';
const k=c.cloneNode(true);k.querySelectorAll('script,style,nav,aside,footer,form,iframe,button,[role=banner],[role=navigation]').forEach(e=>e.remove());
document.documentElement.innerHTML='<head><meta charset=utf-8><title>'+t.replace(/</g,'&lt;')+'</title><style>:root{color-scheme:light dark}body{max-width:42em;margin:3em auto;padding:0 1.2em;font:19px/1.7 Georgia,serif}img,video{max-width:100%;height:auto}a{color:#0a84ff}h1,h2,h3{font-family:system-ui,sans-serif;line-height:1.25}</style></head><body>'+h+k.innerHTML+'</body>';
})();"#;

/// Image dans l'image pour la vidéo la plus grande de la page.
pub const PIP: &str = r#"(()=>{const v=[...document.querySelectorAll('video')].sort((a,b)=>b.videoWidth*b.videoHeight-a.videoWidth*a.videoHeight)[0];if(!v)return;try{if(document.pictureInPictureElement)document.exitPictureInPicture();else v.requestPictureInPicture()}catch(_){}})();"#;

/// Anti-fingerprinting (injecté après le chargement, donc moins strict qu'un vrai blocage au
/// démarrage du document) : écran, processeur, mémoire, langues, bruit sur le canvas.
pub const ANTI_FP: &str = r#"(()=>{if(window.__brzFp)return;window.__brzFp=1;
const d=(o,k,v)=>{try{Object.defineProperty(o,k,{get:()=>v,configurable:true})}catch(_){}};
d(screen,'width',1920);d(screen,'height',1080);d(screen,'availWidth',1920);d(screen,'availHeight',1040);d(screen,'colorDepth',24);d(screen,'pixelDepth',24);
d(navigator,'hardwareConcurrency',4);d(navigator,'deviceMemory',8);d(navigator,'languages',['en-US','en']);d(navigator,'language','en-US');d(navigator,'plugins',[]);
try{const g=HTMLCanvasElement.prototype.toDataURL,b=HTMLCanvasElement.prototype.toBlob,gi=CanvasRenderingContext2D.prototype.getImageData;
const n=c=>{try{const x=c.getContext('2d');if(!x)return;const i=gi.call(x,0,0,Math.min(c.width,16),Math.min(c.height,16));for(let k=0;k<i.data.length;k+=4)i.data[k]^=1;x.putImageData(i,0,0)}catch(_){}};
HTMLCanvasElement.prototype.toDataURL=function(...a){n(this);return g.apply(this,a)};
HTMLCanvasElement.prototype.toBlob=function(...a){n(this);return b.apply(this,a)};
CanvasRenderingContext2D.prototype.getImageData=function(...a){const r=gi.apply(this,a);for(let k=0;k<r.data.length;k+=64)r.data[k]^=1;return r}}catch(_){}
})();"#;

/// Fonction appelée avec la position du clic : renvoie le lien qui s'y trouve par le titre.
pub const PEEK: &str = r#"((x,y)=>{const e=document.elementFromPoint(x,y),a=e&&e.closest&&e.closest('a[href]');if(!a)return;const t=document.title;document.title='\u0001BRZPEEK:'+a.href;setTimeout(()=>{document.title=t},80)})"#;

/// Luminosité du mode sombre : filtre léger sur la page (60 à 100 % selon le réglage).
pub fn dark_intensity(percent: u8) -> String {
    let k = 0.6 + 0.4 * (percent.min(100) as f32 / 100.0);
    format!(
        "(()=>{{let s=document.getElementById('__brz_dark');if(!s){{s=document.createElement('style');s.id='__brz_dark';(document.head||document.documentElement).appendChild(s)}}s.textContent='html{{filter:brightness({k:.2})}}'}})();"
    )
}

/// Surveille les formulaires : prévient Brawzer quand on clique dans un champ d'identifiant
/// (`FORM`) et quand un formulaire avec mot de passe est envoyé (`SAVE`), par le titre de la page.
pub const FORMS: &str = r#"(()=>{if(window.__brzForms)return;window.__brzForms=1;
const send=(t,d)=>{const o=document.title;document.title='\u0001BRZ'+t+':'+d;setTimeout(()=>{document.title=o},80)};
let last=0;
document.addEventListener('focusin',e=>{const i=e.target;if(!i||i.tagName!=='INPUT'||!['password','text','email','tel'].includes(i.type))return;const n=Date.now();if(n-last<1500)return;last=n;send('FORM','')},true);
const grab=f=>{const pw=f.querySelector('input[type=password]');if(!pw||!pw.value)return;const us=[...f.querySelectorAll('input')].filter(i=>['text','email','tel'].includes(i.type)&&i.value).pop();send('SAVE',JSON.stringify({u:us?us.value:'',p:pw.value}))};
document.addEventListener('submit',e=>grab(e.target),true);
document.addEventListener('click',e=>{const b=e.target.closest&&e.target.closest('button,input[type=submit]');if(b&&b.form)grab(b.form)},true);
})();"#;

/// Préfixe commun des messages que la page envoie par son titre.
pub const MSG_PREFIX: &str = "\u{1}BRZ";

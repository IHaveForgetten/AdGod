"use strict";(()=>{(()=>{let ee="adgod-picker-host",te=document.getElementById(ee);if(te){te.remove();return}let r=[],p=0,d=null,D=null,O=0,b=!1,A=!1,x=null,m=document.createElement("div");m.id=ee,m.style.cssText="all: initial; position: fixed; inset: 0; pointer-events: none; z-index: 2147483647;";let ce=m.attachShadow({mode:"open"}),ne=document.createElement("style");ne.textContent=`
    .shield {
      position: fixed;
      inset: 0;
      z-index: 1;
      pointer-events: auto;
      cursor: crosshair;
      background: transparent;
    }
    .shield.locked {
      pointer-events: none;
    }
    .highlight {
      position: fixed;
      z-index: 2;
      pointer-events: none;
      border: 2px solid #6ed084;
      background: rgba(110, 208, 132, 0.16);
      border-radius: 4px;
      box-sizing: border-box;
      transition: all 55ms ease;
    }
    .tag {
      position: fixed;
      z-index: 2;
      pointer-events: none;
      max-width: 72vw;
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
      background: #181a20;
      color: #6ed084;
      font: 600 11px/1.2 "Cascadia Mono", Consolas, monospace;
      padding: 4px 8px;
      border-radius: 4px;
      border: 1px solid rgba(110, 208, 132, 0.55);
      box-shadow: 0 4px 14px rgba(0, 0, 0, 0.45);
    }
    .panel {
      position: fixed;
      right: 20px;
      bottom: 20px;
      width: 380px;
      max-width: calc(100vw - 24px);
      z-index: 3;
      pointer-events: auto;
      background: rgba(24, 26, 32, 0.97);
      color: #f3f4f6;
      border: 1px solid rgba(110, 208, 132, 0.48);
      border-radius: 14px;
      padding: 15px 16px;
      font-family: "Segoe UI", "Microsoft YaHei UI", system-ui, sans-serif;
      box-shadow: 0 20px 56px rgba(0, 0, 0, 0.58);
    }
    h3 { margin: 0 0 5px; font-size: 14.5px; font-weight: 600; color: #6ed084; }
    p { margin: 0 0 9px; font-size: 12px; color: #b4bcc8; line-height: 1.45; }
    .layer-bar {
      display: flex;
      align-items: center;
      gap: 6px;
      margin-bottom: 8px;
      font-size: 11.5px;
      color: #d1d5db;
    }
    .layer-label {
      flex: 1;
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
      font-family: "Cascadia Mono", Consolas, monospace;
      font-size: 11px;
      color: #93c5fd;
    }
    .chips {
      display: flex;
      flex-wrap: wrap;
      gap: 4px;
      margin-bottom: 8px;
    }
    .chip {
      font: 600 10px/1 "Cascadia Mono", Consolas, monospace;
      padding: 3px 6px;
      border-radius: 4px;
      background: rgba(255, 255, 255, 0.08);
      color: #e5e7eb;
      border: 1px solid rgba(255, 255, 255, 0.14);
    }
    .chip.warn {
      background: rgba(245, 158, 11, 0.18);
      color: #fbbf24;
      border-color: rgba(245, 158, 11, 0.4);
    }
    .chip.accent {
      background: rgba(110, 208, 132, 0.16);
      color: #6ed084;
      border-color: rgba(110, 208, 132, 0.4);
    }
    .selector-input {
      width: 100%;
      box-sizing: border-box;
      font: 500 11.5px/1.4 "Cascadia Mono", Consolas, monospace;
      background: rgba(0, 0, 0, 0.42);
      border: 1px solid rgba(255, 255, 255, 0.16);
      border-radius: 7px;
      padding: 7px 9px;
      color: #d1fae5;
      margin-bottom: 9px;
      outline: none;
    }
    .selector-input:focus {
      border-color: #6ed084;
    }
    .row { display: flex; align-items: center; gap: 8px; margin-bottom: 8px; font-size: 12px; }
    input[type="range"] { flex: 1; accent-color: #6ed084; }
    .actions { display: flex; gap: 8px; justify-content: flex-end; margin-top: 4px; }
    button {
      border-radius: 7px;
      border: 1px solid rgba(255, 255, 255, 0.16);
      background: rgba(255, 255, 255, 0.07);
      color: #f3f4f6;
      padding: 5px 11px;
      font-size: 12px;
      font-weight: 500;
      cursor: pointer;
    }
    button:hover { background: rgba(255, 255, 255, 0.14); }
    button:disabled { opacity: 0.4; cursor: default; }
    button.mini { padding: 3px 7px; font-size: 11px; }
    button.primary { background: #6ed084; color: #0a170d; border-color: #6ed084; font-weight: 600; }
  `;let k=document.createElement("div");k.className="shield";let f=document.createElement("div");f.className="highlight",f.style.display="none";let v=document.createElement("div");v.className="tag",v.style.display="none";let _=document.createElement("div");_.className="panel";let oe=document.createElement("h3");oe.textContent="AdGod \u589E\u5F3A\u5143\u7D20\u9009\u62E9\u5668";let F=document.createElement("p");F.textContent="\u60AC\u505C\u76EE\u6807\uFF0C\u6EDA\u8F6E\u6216 \u2191/\u2193 \u53EF\u7A7F\u900F\u5168\u5C4F iframe / \u8B66\u793A\u6846\u5207\u6362\u56FE\u5C42\uFF0C\u70B9\u51FB\u9501\u5B9A\uFF08Esc \u9000\u51FA\uFF09";let $=document.createElement("div");$.className="layer-bar",$.style.display="none";let H=document.createElement("button");H.type="button",H.className="mini",H.textContent="\u4E0A\u4E00\u5C42";let j=document.createElement("span");j.className="layer-label";let I=document.createElement("button");I.type="button",I.className="mini",I.textContent="\u4E0B\u4E00\u5C42",$.append(H,j,I);let M=document.createElement("div");M.className="chips",M.style.display="none";let h=document.createElement("input");h.type="text",h.className="selector-input",h.style.display="none",h.spellcheck=!1;let S=document.createElement("div");S.style.display="none";let Y=document.createElement("div");Y.className="row";let ie=document.createElement("span");ie.textContent="\u7236\u7EA7\u8303\u56F4:";let g=document.createElement("input");g.type="range",g.min="0",g.max="5",g.value="0",Y.append(ie,g);let W=document.createElement("label");W.className="row",W.style.cursor="pointer";let T=document.createElement("input");T.type="checkbox";let se=document.createElement("span");se.textContent="\u9884\u89C8\u9690\u85CF\u6548\u679C\uFF08\u5F3A\u529B\u8986\u76D6 inline !important\uFF09",W.append(T,se);let E=document.createElement("label");E.className="row",E.style.cursor="pointer",E.style.display="none";let N=document.createElement("input");N.type="checkbox",N.checked=!0;let re=document.createElement("span");E.append(N,re),S.append(Y,W,E);let K=document.createElement("div");K.className="actions";let L=document.createElement("button");L.type="button",L.textContent="\u91CD\u9009",L.style.display="none";let V=document.createElement("button");V.type="button",V.textContent="\u53D6\u6D88";let w=document.createElement("button");w.type="button",w.className="primary",w.textContent="\u5C4F\u853D\u6B64\u5143\u7D20",w.style.display="none",K.append(L,V,w),_.append(oe,F,$,M,h,S,K),ce.append(ne,k,f,v,_),document.documentElement.appendChild(m);function G(e){if(!e||!/^https?:\/\//i.test(e))return null;try{let n=new URL(e,location.href).hostname.toLowerCase(),a=location.hostname.toLowerCase();return n&&n!==a&&!n.endsWith(`.${a}`)&&!a.endsWith(`.${n}`)?n:null}catch{return null}}function ae(e){let t=e.tagName.toLowerCase();if(e.parentElement===document.documentElement&&t==="iframe"){let o=G(e.getAttribute("src"));return o?`html > iframe[src*="${o}"]`:"html > iframe"}if(Array.from(e.classList).some(o=>o.startsWith("cloudreve-ad-region")))return'[class*="cloudreve-ad-region"]';let n=["data-cloudreve-ad-control","data-cloudreve-vignette-frame","data-cloudreve-ad-region","data-ad-slot","data-zone","data-ad","data-testid"];for(let o of n)if(e.hasAttribute(o)){let s=e.getAttribute(o);return o==="data-cloudreve-ad-control"||o==="data-cloudreve-vignette-frame"||o==="data-cloudreve-ad-region"?`${t==="aside"?"aside":""}[${o}]`:s&&s.length<48&&!/[\s"']/.test(s)?`${t}[${o}="${s}"]`:`${t}[${o}]`}if(t==="iframe"){let o=G(e.getAttribute("src"));if(o)return`iframe[src*="${o}"]`;if(e.parentElement===document.body&&/2147483647/.test(e.getAttribute("style")||""))return'body > iframe[style*="2147483647"]'}if(e.id&&/^[a-zA-Z][\w-]*$/.test(e.id))return`#${CSS.escape(e.id)}`;let a=Array.from(e.classList).filter(o=>o&&o.length<48&&!o.startsWith("adgod-")).slice(0,3);if(a.length>0)return`${t}.${a.map(o=>CSS.escape(o)).join(".")}`;let u=[],c=e,C=0;for(;c&&c!==document.body&&c!==document.documentElement&&C<3;){let o=c.tagName.toLowerCase();if(c.id&&/^[a-zA-Z][\w-]*$/.test(c.id)){u.unshift(`#${CSS.escape(c.id)}`);break}let s=c.parentElement;if(s){let i=Array.from(s.children).indexOf(c)+1;o+=`:nth-child(${i})`}if(u.unshift(o),s===document.documentElement){u.unshift("html");break}c=s,C++}return u.join(" > ")||t}function X(e){let t=e.getBoundingClientRect(),n=getComputedStyle(e),a=e.tagName==="IFRAME",u=e.parentElement===document.documentElement,c=n.pointerEvents==="none",C=e.getAttribute("style")||"",o=/!important/i.test(C),s=!!e.shadowRoot,i=a?G(e.getAttribute("src")):null;return{el:e,selector:ae(e),width:Math.round(t.width),height:Math.round(t.height),isIframe:a,isHtmlChild:u,isPointerNone:c,hasInlineImportant:o,isShadowHost:s,iframeOriginHost:i}}function le(e,t){let n=m.style.getPropertyValue("display"),a=m.style.getPropertyPriority("display");m.style.setProperty("display","none","important");let u=new Set,c=[],C=s=>{let i=s;if(i instanceof SVGElement)for(;i&&!(i instanceof HTMLElement);)i=i.parentElement;i instanceof HTMLElement&&(i===m||i===document.documentElement||i===document.body||m.contains(i)||u.has(i)||(u.add(i),c.push(i)))};try{let s=document.elementsFromPoint(e,t);for(let l of s)if(C(l),l.shadowRoot&&typeof l.shadowRoot.elementsFromPoint=="function")for(let y of l.shadowRoot.elementsFromPoint(e,t))y.shadowRoot&&C(l);document.querySelectorAll('[data-cloudreve-ad-control], [data-cloudreve-vignette-frame], [data-cloudreve-ad-region], [class*="cloudreve-ad-region"], html > *, body > *, [style*="pointer-events"], [style*="fixed"]').forEach(l=>{if(l===m||l===document.body||l===document.documentElement)return;let y=l.getBoundingClientRect();if(y.width<=0||y.height<=0||e<y.left||e>y.right||t<y.top||t>y.bottom)return;let P=getComputedStyle(l);P.display==="none"||P.visibility==="hidden"||(P.pointerEvents==="none"||P.position==="fixed"||l.parentElement===document.documentElement)&&C(l)})}finally{n?m.style.setProperty("display",n,a):m.style.removeProperty("display")}let o=c.map(X);return o.sort((s,i)=>{let l=U=>{let B=0;return U.isPointerNone&&(B-=40),U.isIframe&&(B-=30),U.isHtmlChild&&(B-=20),U.hasInlineImportant&&(B-=10),B},y=l(s),P=l(i);return y!==P?y-P:s.width*s.height-i.width*i.height}),o}function R(){if(!d||!x)return;let e=(t,n)=>{n[0]?d.style.setProperty(t,n[0],n[1]):d.style.removeProperty(t)};e("display",x.display),e("visibility",x.visibility),e("pointer-events",x.pointerEvents),e("opacity",x.opacity),x=null}function Z(e){R(),x={display:[e.style.getPropertyValue("display"),e.style.getPropertyPriority("display")],visibility:[e.style.getPropertyValue("visibility"),e.style.getPropertyPriority("visibility")],pointerEvents:[e.style.getPropertyValue("pointer-events"),e.style.getPropertyPriority("pointer-events")],opacity:[e.style.getPropertyValue("opacity"),e.style.getPropertyPriority("opacity")]},e.style.setProperty("display","none","important"),e.style.setProperty("visibility","hidden","important"),e.style.setProperty("pointer-events","none","important"),e.style.setProperty("opacity","0","important")}function pe(e){M.innerHTML="";let t=(n,a="")=>{let u=document.createElement("span");u.className=`chip${a?` ${a}`:""}`,u.textContent=n,M.appendChild(u)};t(`${e.width}\xD7${e.height}`),e.isIframe&&t("IFRAME","accent"),e.isHtmlChild&&t("html\u9876\u5C42","warn"),e.isPointerNone&&t("pointer-events: none","warn"),e.hasInlineImportant&&t("inline !important","warn"),e.isShadowHost&&t("Shadow Host","accent")}function q(e){if(!e){f.style.display="none",v.style.display="none",$.style.display="none",M.style.display="none";return}let t=e.el.getBoundingClientRect();f.style.display="block",f.style.left=`${Math.max(0,t.left)}px`,f.style.top=`${Math.max(0,t.top)}px`,f.style.width=`${Math.max(2,t.width)}px`,f.style.height=`${Math.max(2,t.height)}px`;let n=[];e.isIframe&&n.push("IFRAME"),e.isHtmlChild&&n.push("html\u9876\u5C42"),e.isPointerNone&&n.push("penetrate");let a=r.length>1?`[${p+1}/${r.length}] `:"";v.style.display="block",v.style.left=`${Math.max(4,Math.min(window.innerWidth-180,t.left))}px`,v.style.top=`${Math.max(4,t.top-26)}px`,v.textContent=`${a}${e.selector} (${e.width}\xD7${e.height}${n.length?` \xB7 ${n.join(" \xB7 ")}`:""})`,$.style.display=r.length>1?"flex":"none",j.textContent=`\u56FE\u5C42 ${p+1}/${r.length}: ${e.selector}`,H.disabled=p<=0,I.disabled=p>=r.length-1,M.style.display="flex",pe(e)}function Q(){if(!D)return;b&&R();let e=D;for(let n=0;n<O;n++)e.parentElement&&e.parentElement!==document.body&&e.parentElement!==document.documentElement&&(e=e.parentElement);d=e;let t=X(e);h.value=t.selector,q(t),t.iframeOriginHost?(E.style.display="flex",N.checked=!0,re.textContent=`\u540C\u65F6\u5C4F\u853D\u6765\u6E90\u57DF\u540D ||${t.iframeOriginHost}^`):(E.style.display="none",N.checked=!1),b&&Z(d)}function z(e){if(r.length===0)return;let t=Math.max(0,Math.min(r.length-1,e));p=t;let n=r[t];A?(D=n.el,O=0,g.value="0",Q()):q(n)}function J(){b&&R(),window.removeEventListener("keydown",de,!0),m.remove()}function me(e){A||(r=le(e.clientX,e.clientY),p=Math.min(p,Math.max(0,r.length-1)),q(r[p]??null))}function ue(e){r.length<=1||(e.preventDefault(),e.stopPropagation(),z(p+(e.deltaY>0?1:-1)))}function ye(e){if(A)return;e.preventDefault(),e.stopPropagation(),r=le(e.clientX,e.clientY);let t=r[Math.min(p,Math.max(0,r.length-1))];t&&(A=!0,k.classList.add("locked"),D=t.el,O=0,g.value="0",F.textContent="\u5DF2\u9501\u5B9A\u76EE\u6807\uFF1A\u53EF\u5207\u6362\u56FE\u5C42\u3001\u76F4\u63A5\u7F16\u8F91\u9009\u62E9\u5668\u5E76\u9884\u89C8\u9690\u85CF",h.style.display="block",S.style.display="block",L.style.display="inline-flex",w.style.display="inline-flex",Q())}function de(e){e.key==="Escape"?J():e.key==="ArrowUp"&&r.length>1?(e.preventDefault(),z(p-1)):e.key==="ArrowDown"&&r.length>1&&(e.preventDefault(),z(p+1))}H.addEventListener("click",()=>z(p-1)),I.addEventListener("click",()=>z(p+1)),g.addEventListener("input",()=>{O=Number(g.value)||0,Q()}),T.addEventListener("change",()=>{d&&(T.checked?(b=!0,Z(d)):(R(),b=!1))}),L.addEventListener("click",()=>{b&&R(),A=!1,b=!1,T.checked=!1,k.classList.remove("locked"),h.style.display="none",S.style.display="none",E.style.display="none",L.style.display="none",w.style.display="none",F.textContent="\u60AC\u505C\u76EE\u6807\uFF0C\u6EDA\u8F6E\u6216 \u2191/\u2193 \u53EF\u7A7F\u900F\u5168\u5C4F iframe / \u8B66\u793A\u6846\u5207\u6362\u56FE\u5C42\uFF0C\u70B9\u51FB\u9501\u5B9A\uFF08Esc \u9000\u51FA\uFF09"}),V.addEventListener("click",J),w.addEventListener("click",async()=>{if(!d)return;let e=h.value.trim()||ae(d),t=X(d);Z(d),d.tagName==="IFRAME"&&d.parentElement===document.documentElement&&(d.setAttribute("src","about:blank"),d.remove()),await chrome.runtime.sendMessage({type:"ADD_COSMETIC_RULE",domain:location.hostname,selector:e}),N.checked&&t.iframeOriginHost&&await chrome.runtime.sendMessage({type:"ADD_QUICK_RULE",rule:`||${t.iframeOriginHost}^`,comment:"Blocked third-party iframe origin via Element Picker"}),b=!1,x=null,J()}),k.addEventListener("mousemove",me),k.addEventListener("wheel",ue,{passive:!1}),k.addEventListener("click",ye),window.addEventListener("keydown",de,!0)})();})();

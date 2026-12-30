import {useEffect, useRef, useState} from "react";
import type {CSSProperties, PointerEvent as ReactPointerEvent, ReactNode} from "react";
import {invoke,isTauri} from "@tauri-apps/api/core";
import {Icon} from "./Icon";
import {overlayView,type Mode} from "./overlay";
import type {Capture} from "./recording";
import {directionLabel} from "./translation";
import {floatingAlpha, floatingButtonAlpha, readAppearance} from "./appearance";
import {captureError} from "./captureErrors";
import "./floating.css";

type Status = {snapshot: Capture; mode: Mode; ru: boolean; usage?: string};
const bus = "scriba-overlay";
type EditMessage = {type:"edit"; text:string};
type SpellIssue = {start:number; length:number; suggestions:string[]};
type Translate = (ru:string,en:string)=>string;
export function OverlayControl({t,visible,snapshot,usage,action,onEdit}:{
  t:Translate; visible:boolean; snapshot:Capture; usage?: string; action:(command:"toggle"|"cancel")=>void; onEdit?:(text:string)=>void
}){
  // The microphone button always follows the caret; the transcript panel has
  // its own pin switch, so the old "pinned button" mode is folded into caret.
  const [mode,setMode]=useState<Mode>(() => {
    const saved=localStorage.getItem("overlay");
    return saved==="keys" ? "keys" : "caret";
  });
  const [volume,setVolume]=useState(()=>Number(localStorage.getItem("cue") ?? 0));
  const previous=useRef(snapshot.phase);
  const channel=useRef<BroadcastChannel|null>(null);
  const ru=t("ru","en")==="ru";
  const send=()=>channel.current?.postMessage({snapshot,mode,ru,usage});
  const callbacks=useRef({action,send,edit:onEdit});
  callbacks.current={action,send,edit:onEdit};
  useEffect(()=>{
    if (!isTauri()) return;
    const c=new BroadcastChannel(bus);
    channel.current=c;
    c.onmessage=({data})=>{
      if (data==="ready") callbacks.current.send();
      if (data==="toggle" || data==="cancel") callbacks.current.action(data);
      if (data && typeof data==="object" && data.type==="edit" && typeof data.text==="string") {
        callbacks.current.edit?.(data.text);
      }
    };
    return ()=>c.close();
  },[]);
  useEffect(()=>{
    send();
    const before=previous.current;
    previous.current=snapshot.phase;
    if (!volume || before===snapshot.phase) return;
    const frequency=snapshot.error ? 180 : snapshot.phase==="recording" ? 740 :
      snapshot.phase==="off" ? (snapshot.text!==undefined ? 900 : 350) : 0;
    if (!frequency) return;
    const ctx=new AudioContext();
    const tone=ctx.createOscillator(), gain=ctx.createGain();
    tone.frequency.value=frequency;
    gain.gain.value=volume/500;
    gain.gain.exponentialRampToValueAtTime(.0001,ctx.currentTime+.14);
    tone.connect(gain).connect(ctx.destination);
    tone.onended=()=>void ctx.close();
    tone.start(); tone.stop(ctx.currentTime+.15);
  },[snapshot.phase,snapshot.level,snapshot.text,snapshot.preview,snapshot.error,ru,mode,usage]);
  if(!visible) return null;
  return <details>
    <summary>{t("Плавающее окно и сигналы","Floating window and cues")}</summary>
    <label>{t("Кнопка микрофона","Microphone button")}
      <select value={mode} onChange={e=>{setMode(e.target.value as Mode);localStorage.setItem("overlay",e.target.value)}}>
        <option value="caret">{t("У курсора","At caret")}</option>
        <option value="keys">{t("Только клавиши","Keyboard only")}</option>
      </select>
    </label>
    <small>{t("Кнопка микрофона появляется у текстового курсора. Окно текста можно таскать мышью за заголовок; переключатель-закрепка рядом с × фиксирует его на месте — без него окно снова следует за курсором, как раньше.",
      "The microphone button appears at the text cursor. Drag the transcript window by its header; the pin switch next to × keeps it in place — otherwise the window follows the cursor as before.")}</small>
    <label>{t("Громкость сигналов","Cue volume")}
      <input type="range" value={volume} onChange={e=>{setVolume(e.target.valueAsNumber);localStorage.setItem("cue",e.target.value)}}/>
      {volume}%
    </label>
  </details>;
}

export function Floating(){
  const [state,setState]=useState<Status>({snapshot:{phase:"off",level:0},mode:"keys",ru:false});
  const [dismissed,setDismissed]=useState(false);
  const [seconds,setSeconds]=useState(0);
  const [edited,setEdited]=useState<string|null>(null);
  const [issues,setIssues]=useState<SpellIssue[]>([]);
  const [caret,setCaret]=useState<number|null>(null);
  const [pinnedPos,setPinnedPos]=useState<{x:number;y:number}|null>(() => {
    try {
      const raw=JSON.parse(localStorage.getItem("overlay.pos") ?? "null");
      return raw && Number.isFinite(raw.x) && Number.isFinite(raw.y) ? {x:raw.x,y:raw.y} : null;
    } catch { return null; }
  });
  const [panelPin,setPanelPin]=useState<boolean>(() => {
    try { return localStorage.getItem("overlay.panelPin") === "1"; } catch { return false; }
  });
  const [appearance,setAppearance]=useState(() => {
    try { return readAppearance(localStorage.getItem("scribademon.appearance")); }
    catch { return readAppearance(null); }
  });
  const channel=useRef<BroadcastChannel|null>(null);
  const textRef=useRef<HTMLDivElement|null>(null);
  const areaRef=useRef<HTMLTextAreaElement|null>(null);
  const editingRef=useRef(false);
  const mirrorRef=useRef<HTMLDivElement|null>(null);
  const drag=useRef<{x:number;y:number;moved:boolean}|null>(null);
  useEffect(()=>{
    const sync=(event:StorageEvent)=>{
      if (event.key!=="scribademon.appearance") return;
      try { setAppearance(readAppearance(localStorage.getItem("scribademon.appearance"))); }
      catch { setAppearance(readAppearance(null)); }
    };
    window.addEventListener("storage",sync);
    return ()=>window.removeEventListener("storage",sync);
  },[]);
  useEffect(()=>{
    const c=new BroadcastChannel(bus);
    channel.current=c;
    c.onmessage=({data})=>{setState(data);setDismissed(false)};
    c.postMessage("ready");
    return ()=>c.close();
  },[]);
  const {snapshot,mode,ru,usage}=state;
  const {phase,text,preview,error,level,translation,receipt,delivering,session,place}=snapshot;
  const view=overlayView(mode,dismissed ? {phase:"off",level:0} : snapshot);
  const t:Translate=(r,e)=>ru?r:e;
  useEffect(()=>{
    if (!isTauri()) return;
    // Only the transcript panel can be pinned (its header switch); the
    // microphone button always follows the text cursor and never gets in the way.
    const pinned = view === "panel" && panelPin && pinnedPos !== null;
    const place=()=>void invoke("place_overlay",{
      view, pinned,
      x: pinned ? pinnedPos?.x ?? null : null,
      y: pinned ? pinnedPos?.y ?? null : null
    }).catch(console.error);
    place();
    if (view!=="hidden") {
      const id=setInterval(place,400);
      return ()=>clearInterval(id);
    }
  },[mode,view,panelPin,pinnedPos]);
  useEffect(()=>{
    if(phase!=="recording" && phase!=="testing") return;
    const start=Date.now();
    setSeconds(0);
    const id=setInterval(()=>setSeconds(Math.floor((Date.now()-start)/1000)),500);
    return ()=>clearInterval(id);
  },[phase]);
  useEffect(()=>{
    const node=areaRef.current ?? textRef.current;
    if (node && document.activeElement!==node) node.scrollTop=node.scrollHeight;
  },[text,preview,error]);
  useEffect(()=>{ setEdited(null); },[phase,session,place]);
  useEffect(()=>{ if (!editingRef.current) setEdited(null); },[text,session,place]);
  const editable=phase==="off" && !delivering && !error && !!text && receipt!=="inserted" && receipt!=="confirm";
  const value=edited ?? (text ?? "");
  const send=(message:string|EditMessage)=>channel.current?.postMessage(message);
  // Offline spelling (Windows dictionaries) of the editable result; the text
  // stays on the machine and the check runs after a short pause in editing.
  useEffect(()=>{
    if (!editable) {
      setIssues([]);
      return;
    }
    const timer=window.setTimeout(()=>{
      void invoke<SpellIssue[]>("spell_check",{text:value})
        .then(next=>setIssues(Array.isArray(next)?next:[]))
        .catch(()=>setIssues([]));
    },450);
    return ()=>window.clearTimeout(timer);
  },[editable,value]);
  const active=caret===null ? null :
    issues.find(issue=>caret>=issue.start && caret<=issue.start+issue.length) ?? null;
  function applySuggestion(replacement:string) {
    const issue=active;
    if (!issue) return;
    const next=value.slice(0,issue.start)+replacement+value.slice(issue.start+issue.length);
    setEdited(next);
    send({type:"edit", text:next});
    setIssues([]);
    setCaret(issue.start+replacement.length);
  }
  function mirrorContent(textValue:string, list:SpellIssue[]):ReactNode[] {
    const parts:ReactNode[]=[];
    let cursor=0;
    const sorted=[...list].sort((a,b)=>a.start-b.start);
    sorted.forEach((issue,index)=>{
      if (issue.start<cursor || issue.start>=textValue.length) return;
      const end=Math.min(textValue.length,issue.start+issue.length);
      if (issue.start>cursor) parts.push(textValue.slice(cursor,issue.start));
      parts.push(<span key={`typo-${index}-${issue.start}`} className="float-typo">{textValue.slice(issue.start,end)}</span>);
      cursor=end;
    });
    if (cursor<textValue.length) parts.push(textValue.slice(cursor));
    return parts;
  }
  function beginDrag(event:ReactPointerEvent) {
    if (event.button!==0) return;
    const target=event.target as HTMLElement;
    if (target.closest("button, textarea, input, select, label, a")) return;
    drag.current={x:event.screenX,y:event.screenY,moved:false};
    try { (event.currentTarget as Element).setPointerCapture(event.pointerId); } catch { /* drag still works */ }
  }
  function moveDrag(event:ReactPointerEvent) {
    const current=drag.current;
    if (!current || current.moved) return;
    if (Math.abs(event.screenX-current.x)+Math.abs(event.screenY-current.y)<5) return;
    current.moved=true;
    void (async () => {
      try {
        const result=await invoke<[number,number,boolean]>("overlay_drag");
        if (Array.isArray(result) && result[2]) {
          const next={x:result[0],y:result[1]};
          setPinnedPos(next);
          // Moving the panel by hand pins it where it was dropped.
          setPanelPin(true);
          try {
            localStorage.setItem("overlay.pos",JSON.stringify(next));
            localStorage.setItem("overlay.panelPin","1");
          } catch { /* keep this run only */ }
        }
      } catch { /* dragging is best effort */ }
    })();
  }
  function endDrag() {
    drag.current=null;
  }
  async function changePanelPin(checked:boolean) {
    if (checked) {
      // Always pin the panel where it currently is (next to the caret), not
      // at a position remembered from an earlier drag.
      let position:{x:number;y:number}|null=null;
      try {
        const current=await invoke<[number,number]|null>("overlay_position");
        if (Array.isArray(current)) position={x:current[0],y:current[1]};
      } catch { /* fall back to the remembered position */ }
      if (!position) position=pinnedPos;
      if (!position) return;
      setPinnedPos(position);
      try { localStorage.setItem("overlay.pos",JSON.stringify(position)); } catch { /* this run only */ }
    }
    setPanelPin(checked);
    try { localStorage.setItem("overlay.panelPin",checked?"1":"0"); } catch { /* this run only */ }
  }
  const alphaStyle={"--float-alpha": floatingAlpha(appearance.opacity)} as CSSProperties;
  const buttonStyle={"--float-alpha": floatingButtonAlpha(appearance.opacity)} as CSSProperties;
  if(view==="hidden") return null;
  if(view==="button") return <button className="float-mic" title={usage || undefined} style={buttonStyle}
    aria-label={t("Начать диктовку","Start dictation") + (usage ? `. ${usage}` : "")}
    onClick={()=>send("toggle")}><Icon name="mic"/></button>;
  return <div className="float-panel" title={usage || undefined} style={alphaStyle}
    onPointerDown={beginDrag} onPointerMove={moveDrag} onPointerUp={endDrag} onPointerCancel={endDrag}>
    <div>
      {phase==="recording" && <button onClick={()=>send("toggle")}>{t("Стоп","Stop")}</button>}
      {phase==="off" && <button className="float-start" aria-label={t("Начать диктовку","Start dictation")}
        title={t("Начать новую запись","Start a new recording")} onClick={()=>send("toggle")}><Icon name="mic"/></button>}
      <strong>{phase==="processing" ? t("Обработка…","Processing…") :
        phase==="opening" ? t("Запуск…","Starting…") : phase==="off" ?
        (error ? t("Ошибка записи","Capture error") : t("Текст","Transcript")) :
        Math.floor(seconds/60)+":"+String(seconds%60).padStart(2,"0")}</strong>
      {usage && <small className="float-api" title={usage} aria-label={usage}>API</small>}
      <span className="float-actions">
        <button className={panelPin ? "float-pin pinned" : "float-pin"} aria-pressed={panelPin}
          aria-label={panelPin ? t("Открепить окно","Unpin the window") : t("Закрепить окно на месте","Pin the window in place")}
          title={panelPin ? t("Закреплено — нажмите, чтобы окно снова следовало за курсором","Pinned — click to follow the cursor again")
            : t("Закрепить окно на месте","Pin the window in place")}
          onClick={()=>void changePanelPin(!panelPin)}>📌</button>
        <button aria-label={t("Закрыть","Close")} onClick={()=>phase==="off"?setDismissed(true):send("cancel")}>×</button>
      </span>
    </div>
    {text || preview || error ? (editable ?
      <>
        <div className="float-edit">
          <div className="float-mirror" aria-hidden="true" ref={mirrorRef}>{mirrorContent(value,issues)}</div>
          <textarea className="float-text" ref={areaRef} value={value} spellCheck={false}
            onFocus={()=>{editingRef.current=true}}
            onBlur={()=>{editingRef.current=false}}
            onClick={event=>setCaret(event.currentTarget.selectionStart)}
            onKeyUp={event=>setCaret(event.currentTarget.selectionStart)}
            onSelect={event=>setCaret(event.currentTarget.selectionStart)}
            onScroll={event=>{ if (mirrorRef.current) mirrorRef.current.scrollTop=event.currentTarget.scrollTop; }}
            onChange={event=>{ setEdited(event.target.value); setCaret(event.target.selectionStart); send({type:"edit", text:event.target.value}); }}/>
        </div>
        {text && translation && <small className="float-direction">{directionLabel(translation,t)}</small>}
        {active && active.suggestions.length > 0 && <div className="float-suggestions">
          {active.suggestions.slice(0,5).map((suggestion,index)=>
            <button key={`${suggestion}-${index}`} onClick={()=>applySuggestion(suggestion)}>{suggestion}</button>)}
        </div>}
      </> :
      <div className="float-text" ref={textRef}>{error ? (captureError(error,t) ?? t("Проверьте настройки микрофона и модели.","Check the microphone and model settings.")) : text || preview}
        {text && translation && <small className="float-direction">{directionLabel(translation,t)}</small>}</div>) :
      <div className="float-level">{Array.from({length:24},(_,i)=><i key={i} style={{height:2+Math.min(100,level)*(.12+.26*Math.cos(i*2)**2)}}/>)}{Math.round(level)}%</div>}
  </div>;
}

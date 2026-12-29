import {useEffect, useRef, useState} from "react";
import type {CSSProperties} from "react";
import {invoke,isTauri} from "@tauri-apps/api/core";
import {Icon} from "./Icon";
import {overlayView,type Mode} from "./overlay";
import type {Capture} from "./recording";
import {directionLabel} from "./translation";
import {floatingAlpha, readAppearance} from "./appearance";
import {captureError} from "./captureErrors";
import "./floating.css";

type Status = {snapshot: Capture; mode: Mode; ru: boolean; usage?: string};
const bus = "scriba-overlay";
type EditMessage = {type:"edit"; text:string};
type Translate = (ru:string,en:string)=>string;
export function OverlayControl({t,visible,snapshot,usage,action,onEdit}:{
  t:Translate; visible:boolean; snapshot:Capture; usage?: string; action:(command:"toggle"|"cancel")=>void; onEdit?:(text:string)=>void
}){
  const [mode,setMode]=useState<Mode>(() => {
    const saved=localStorage.getItem("overlay");
    return saved==="pin" || saved==="keys" ? saved : "caret";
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
        <option value="pin">{t("Закрепить в углу","Pin to corner")}</option>
        <option value="keys">{t("Только клавиши","Keyboard only")}</option>
      </select>
    </label>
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
  const [appearance,setAppearance]=useState(() => {
    try { return readAppearance(localStorage.getItem("scribademon.appearance")); }
    catch { return readAppearance(null); }
  });
  const channel=useRef<BroadcastChannel|null>(null);
  const textRef=useRef<HTMLDivElement|null>(null);
  const areaRef=useRef<HTMLTextAreaElement|null>(null);
  const editingRef=useRef(false);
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
    const place=()=>void invoke("place_overlay",{view,pinned:mode==="pin"}).catch(console.error);
    place();
    if (view!=="hidden") {
      const id=setInterval(place,400);
      return ()=>clearInterval(id);
    }
  },[mode,view]);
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
  const alphaStyle={"--float-alpha": floatingAlpha(appearance.opacity)} as CSSProperties;
  if(view==="hidden") return null;
  if(view==="button") return <button className="float-mic" title={usage || undefined} aria-label={t("Начать диктовку","Start dictation") + (usage ? `. ${usage}` : "")} onClick={()=>send("toggle")}><Icon name="mic"/></button>;
  return <div className="float-panel" title={usage || undefined} style={alphaStyle}>
    <div>
      {phase==="recording" && <button onClick={()=>send("toggle")}>{t("Стоп","Stop")}</button>}
      <strong>{phase==="processing" ? t("Обработка…","Processing…") :
        phase==="opening" ? t("Запуск…","Starting…") : phase==="off" ?
        (error ? t("Ошибка записи","Capture error") : t("Текст","Transcript")) :
        Math.floor(seconds/60)+":"+String(seconds%60).padStart(2,"0")}</strong>
      {usage && <small className="float-api" title={usage} aria-label={usage}>API</small>}
      <button aria-label={t("Закрыть","Close")} onClick={()=>phase==="off"?setDismissed(true):send("cancel")}>×</button>
    </div>
    {text || preview || error ? (editable ?
      <>
        <textarea className="float-text" ref={areaRef} value={value} spellCheck={false}
          onFocus={()=>{editingRef.current=true}}
          onBlur={()=>{editingRef.current=false}}
          onChange={event=>{ setEdited(event.target.value); send({type:"edit", text:event.target.value}); }}/>
        {text && translation && <small className="float-direction">{directionLabel(translation,t)}</small>}
      </> :
      <div className="float-text" ref={textRef}>{error ? (captureError(error,t) ?? t("Проверьте настройки микрофона и модели.","Check the microphone and model settings.")) : text || preview}
        {text && translation && <small className="float-direction">{directionLabel(translation,t)}</small>}</div>) :
      <div className="float-level">{Array.from({length:24},(_,i)=><i key={i} style={{height:2+Math.min(100,level)*(.12+.26*Math.cos(i*2)**2)}}/>)}{Math.round(level)}%</div>}
  </div>;
}

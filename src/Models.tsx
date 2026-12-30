import {useEffect, useState} from "react";
import {invoke, isTauri} from "@tauri-apps/api/core";
import "./models.css";
import {liteModel,retention} from "./profiles";
import {onboardingRecord,readCompletion,saveCompletion} from "./onboarding";

type Status = {
  catalog: {name:string; size:number}[];
  installed: {id:number; name:string; path:string; managed:boolean}[];
  bytes:number[]; active:string; speed:number; verifying:boolean; error:string|null;
};
const mb = (n:number) => (n/1048576).toFixed(1);
export function Models({t}:{t:(ru:string,en:string)=>string}) {
  const [state,setState]=useState<Status>();
  const [path,setPath]=useState("");
  const [error,setError]=useState("");
  const [confirm,setConfirm]=useState<number>();
  const desktop=isTauri();
  const [idle,setIdle]=useState(()=>String(retention(localStorage.getItem("profile.idle")) ?? "always"));
  const [pending,setPending]=useState("");
  const [selected,setSelected]=useState(()=>localStorage.getItem("profile.path"));
  const [balanced,setBalanced]=useState<string|null>(null);
  useEffect(()=>{
    if(!pending || !state)return;
    const path=liteModel(pending,state.installed,false);
    if(path){
      localStorage.setItem("profile.path",path);
      setSelected(path);
      window.dispatchEvent(new Event("lite-ready"));
      setPending("");
    }else if(state.error)setPending("");
  },[pending,state]);
  const refresh=()=>{
    void invoke<Status>("model_status").then(setState).catch(()=>setError("disk"));
    if(!desktop)return;
    void invoke<string|null>("gigaam_model").then(path=>setBalanced(path??null)).catch(()=>setBalanced(null));
  };
  useEffect(()=>{
    if(!desktop)return;
    void refresh();
    const timer=setInterval(refresh,800);
    return ()=>clearInterval(timer);
  },[desktop]);
  function applyBalanced(){
    if(!balanced)return;
    try { localStorage.setItem("profile.path",balanced); }
    catch { setError("disk"); return; }
    setSelected(balanced);
    // Keep the stored profile in sync when onboarding is already complete.
    try {
      const completion=readCompletion(localStorage);
      if(completion.done){
        const next={...completion, profile:"balanced" as const};
        saveCompletion(localStorage,next);
        if(desktop)void invoke("set_onboarding",{onboarding:onboardingRecord(next)}).catch(()=>{});
      }
    } catch { /* the chosen path is enough to run */ }
    window.dispatchEvent(new Event("lite-ready"));
  }
  async function act(action:string,value:string){
    setError("");
    try {
      await invoke("model_action",{action,value});
      if(action==="register")setPath("");
      setConfirm(undefined);
      await refresh();
    }catch(e){setError(String(e))}
  }
  const problem=error||state?.error;
  const messages:Record<string,string>={
    model:t("Проверьте папку модели Vosk.","Check the Vosk model folder."),
    network:t("Загрузка прервана. Можно продолжить.","Download interrupted. Resume when online."),
    checksum:t("Контрольная сумма неверна. Повторите загрузку.","Checksum mismatch. Try downloading again."),
    disk:t("Проверьте свободное место и доступ к папке.","Check available disk space and permissions."),
    busy:t("Дождитесь окончания операции.","Wait for the current operation to finish.")
  };
  return <div className="model-list">
    <section>
      <h3>{t("Профиль качества","Quality profile")}</h3>
      <p>{t("Lite использует компактные модели Vosk на CPU. Balanced использует GigaAM v3 CTC для русского языка (около 1,5 ГБ RAM, локальный Python-воркер, без потокового предпросмотра). Quality недоступна в этой версии. Новая модель применяется после окончания сеанса.",
        "Lite uses compact Vosk models on CPU. Balanced uses GigaAM v3 CTC for Russian (about 1.5 GB RAM, a local Python worker, no streaming preview). Quality is unavailable in this release. Changes apply when the session ends.")}</p>
      {state?.catalog.map(({name})=>{
        const ready=liteModel(name,state.installed,false);
        return <button key={name} disabled={!!state.active} onClick={()=>{
          setPending(name);
          if(!ready)void act("start",name);
        }}>Lite · {name.includes("-ru-")?"RU":"EN"} · {ready ? selected===ready?t("Выбрано","Selected"):t("Применить","Apply"):t("Скачать и выбрать","Download and select")}</button>
      })}
      <button disabled={!!state?.active||!balanced} onClick={applyBalanced}
        title={balanced??t("GigaAM не найден на этом компьютере","GigaAM was not found on this computer")}>
        Balanced · GigaAM v3 CTC · RU · {balanced ? (selected===balanced?t("Выбрано","Selected"):t("Применить","Apply")) : t("Недоступно","Unavailable")}
      </button>
      <label>{t("Выгрузка модели из RAM","Unload weights from RAM")}
        <select value={idle} disabled={!desktop} onChange={async e=>{
          const next=e.target.value;
          try {
            await invoke("set_retention",{minutes:retention(next)});
            localStorage.setItem("profile.idle",next);setIdle(next);
          }catch{setError("disk")}
        }}>
          <option value="0">{t("Сразу после сеанса","After each session")}</option>
          {[1,5,15,30].map(m=><option key={m} value={m}>{m} {t("мин","min")}</option>)}
          <option value="always">{t("Оставлять в памяти","Keep loaded")}</option>
        </select>
      </label>
    </section>
    <h3>{t("Распознавание речи · Vosk","Speech recognition · Vosk")}</h3>
    {!desktop && <p>{t("Каталог доступен в приложении Windows.","Open the Windows app to manage models.")}</p>}
    {problem && <p role="alert">{messages[problem]||t("Операция не выполнена.","Operation failed.")}</p>}
    {state?.catalog.map(({name,size},index)=>{
      const active=state.active===name;
      const bytes=state.bytes[index];
      const verified=state.installed.some(row=>row.name===name);
      const eta=state.speed>0?Math.ceil(Math.max(0,size-bytes)/state.speed):0;
      return <section key={name}>
        <strong>{name.includes("-ru-")?t("Русский","Russian"):t("Английский","English")} · {mb(size)} MiB</strong>
        <small>{name} · Apache 2.0</small>
        {(active||bytes>0)&&<><progress max={size} value={bytes}/>
        <small>{mb(bytes)} / {mb(size)} MiB {active&&(state.verifying?t("Проверка…","Verifying…"):
          mb(state.speed)+" MiB/s · "+(eta?eta+t(" с"," s"):t("Оцениваем время","Estimating time")))}</small></>}
        <div>
         {active?<button disabled={state.verifying} onClick={()=>act("pause",name)}>{t("Пауза","Pause")}</button>:
          <button className="primary" disabled={!!state.active} onClick={()=>act("start",name)}>
           {bytes?t("Продолжить","Resume"):verified?t("Переустановить","Reinstall"):t("Скачать","Download")}</button>}
         {(active||bytes>0)&&<button disabled={!!state.active&&(!active||state.verifying)} onClick={()=>{setPending("");void act("cancel",name)}}>{t("Отменить","Cancel")}</button>}
        </div>
      </section>
    })}
    <h3>{t("Локальные модели","Local models")}</h3>
    <section>
      <label>{t("Папка распакованной модели Vosk","Extracted Vosk model folder")}
        <input value={path} disabled={!desktop} onChange={e=>setPath(e.target.value)} placeholder="C:\Models\vosk-model-small-ru-0.22"/>
      </label>
      <button disabled={!desktop||!path.trim()} onClick={()=>act("register",path.trim())}>{t("Добавить","Add")}</button>
    </section>
    {state?.installed.map(row=><section key={row.id}><small>{row.path}</small>
      {row.managed && confirm!==row.id?
        <button disabled={!!state.active} onClick={()=>setConfirm(row.id)}>{t("Удалить","Delete")}</button>:
        <div><button disabled={!!state.active} onClick={()=>act("remove",String(row.id))}>
          {row.managed?t("Удалить файлы модели","Delete model files"):t("Убрать из списка","Forget folder")}</button>
        {row.managed&&<button onClick={()=>setConfirm(undefined)}>{t("Отмена","Cancel")}</button>}</div>}
    </section>)}
  </div>
}

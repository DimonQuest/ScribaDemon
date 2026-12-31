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
type AddonStatus = { active:boolean; bytes:number; total:number; speed:number; verifying:boolean; error:string|null };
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
  const [addon,setAddon]=useState<AddonStatus|null>(null);
  const [customPath,setCustomPath]=useState("");
  const [customNote,setCustomNote]=useState("");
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
  useEffect(()=>{
    if(!desktop)return;
    void invoke<AddonStatus>("balanced_addon_status").then(setAddon).catch(()=>{});
  },[desktop]);
  useEffect(()=>{
    if(!desktop||!addon?.active)return;
    const timer=setInterval(()=>{ void invoke<AddonStatus>("balanced_addon_status").then(setAddon).catch(()=>{}); },700);
    return ()=>clearInterval(timer);
  },[desktop,addon?.active]);
  async function downloadBalanced(){
    setError("");
    try {
      await invoke("balanced_addon_start");
      setAddon({active:true,bytes:0,total:0,speed:0,verifying:false,error:null});
    }catch(e){ setError(String(e)); }
  }
  function cancelBalanced(){ void invoke("balanced_addon_cancel").catch(()=>{}); }
  function useModel(path:string,kind:"lite"|"balanced"){
    localStorage.setItem("profile.path",path);
    setSelected(path);
    // Keep the stored profile in sync when onboarding is already complete.
    try {
      const completion=readCompletion(localStorage);
      if(completion.done){
        const next={...completion, profile:kind};
        saveCompletion(localStorage,next);
        if(desktop)void invoke("set_onboarding",{onboarding:onboardingRecord(next)}).catch(()=>{});
      }
    } catch { /* the chosen path is enough to run */ }
    window.dispatchEvent(new Event("lite-ready"));
  }
  function applyBalanced(){
    if(!balanced)return;
    try { useModel(balanced,"balanced"); }
    catch { setError("disk"); }
  }
  async function browseModel(){
    setError("");
    try {
      const chosen=await invoke<string|null>("browse_folder",{title:t("Выберите папку модели","Choose the model folder")});
      if(chosen)setCustomPath(chosen);
    } catch { setError("disk"); }
  }
  async function applyCustom(){
    const value=customPath.trim();
    if(!value)return;
    setError("");
    setCustomNote("");
    try {
      const kind=await invoke<string>("speech_model_kind",{path:value});
      if(kind!=="lite" && kind!=="balanced")throw new Error("model");
      useModel(value,kind);
      setCustomNote(kind==="balanced"
        ? t("Выбрана модель Balanced (GigaAM, русский).","Balanced model selected (GigaAM, Russian).")
        : t("Выбрана модель Lite (Vosk).","Lite model selected (Vosk)."));
    } catch(e){ setError(String(e)); }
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
    model:t("Проверьте папку модели Vosk или GigaAM.","Check the Vosk or GigaAM model folder."),
    engine:t("Не удалось запустить локальный движок распознавания. Проверьте Python и воркер GigaAM.","Could not start the local speech engine. Check the GigaAM Python environment and worker."),
    network:t("Загрузка прервана. Можно продолжить.","Download interrupted. Resume when online."),
    checksum:t("Контрольная сумма неверна. Повторите загрузку.","Checksum mismatch. Try downloading again."),
    disk:t("Проверьте свободное место и доступ к папке.","Check available disk space and permissions."),
    busy:t("Дождитесь окончания операции.","Wait for the current operation to finish."),
    archive:t("Архив аддона повреждён или неполный. Повторите загрузку.","The add-on archive is damaged or incomplete. Download it again."),
    runtime:t("Не удалось запустить загрузку. Проверьте curl.exe и tar.exe в Windows.","Could not start the download. Check curl.exe and tar.exe in Windows.")
  };
  return <div className="model-list">
    <section>
      <h3>{t("Профиль качества","Quality profile")}</h3>
      <p>{t("Lite использует компактные модели Vosk на CPU (≈0,3 ГБ RAM). Balanced использует GigaAM v3 CTC для русского языка (≈1,5 ГБ RAM, локальный Python-воркер, без потокового предпросмотра). Quality недоступна в этой версии. Новая модель применяется после окончания сеанса.",
        "Lite uses compact Vosk models on CPU (≈0.3 GB RAM). Balanced uses GigaAM v3 CTC for Russian (≈1.5 GB RAM, a local Python worker, no streaming preview). Quality is unavailable in this release. Changes apply when the session ends.")}</p>
      {state?.catalog.map(({name})=>{
        const ready=liteModel(name,state.installed,false);
        return <button key={name} disabled={!!state.active} onClick={()=>{
          setPending(name);
          if(!ready)void act("start",name);
        }}>Lite · {name.includes("-ru-")?"RU":"EN"} (≈0,3 ГБ RAM) · {ready ? selected===ready?t("Выбрано","Selected"):t("Применить","Apply"):t("Скачать и выбрать","Download and select")}</button>
      })}
      {balanced ? (
        <button disabled={!!state?.active} onClick={applyBalanced}
          title={balanced}>
          Balanced · GigaAM v3 CTC · RU (≈1,5 ГБ RAM) · {selected===balanced?t("Выбрано","Selected"):t("Применить","Apply")}
        </button>
      ) : addon?.active ? (
        <>
          <button disabled onClick={()=>cancelBalanced()}>Balanced · {t("Скачивание","Downloading")}: {mb(addon.bytes)} / {mb(addon.total)} {t("МБ","MB")} · {mb(addon.speed)} {t("МБ/с","MB/s")}</button>
          <button onClick={()=>cancelBalanced()}>{t("Отмена","Cancel")}</button>
        </>
      ) : (
        <button disabled={!desktop} onClick={()=>void downloadBalanced()}
          title={t("Скачать модель GigaAM и локальное Python-окружение (≈670 МБ) и установить Balanced.",
            "Download the GigaAM model and the local Python environment (≈670 MB) and install Balanced.")}>
          Balanced · GigaAM v3 CTC · RU (≈1,5 ГБ RAM) · {t("Скачать и установить (≈670 МБ)","Download and install (≈670 MB)")}
        </button>
      )}
      {addon?.error && !addon.active && <p role="alert">{messages[addon.error]||t("Не удалось установить Balanced.","Could not install Balanced.")}</p>}
      <small>{t("Модели на диске: Lite RU — 87 МБ, EN — 68 МБ; Balanced GigaAM — 421 МБ (скачивается отдельным аддоном ≈670 МБ: модель + Python-окружение + воркер).",
        "On disk: Lite RU — 87 MB, EN — 68 MB; Balanced GigaAM — 421 MB (downloaded as an add-on of ≈670 MB: model + Python environment + worker).")}</small>
      <label>{t("Своя модель: путь к папке","Custom model: folder path")}
        <input value={customPath} disabled={!desktop} spellCheck={false}
          placeholder={t("E:\\Models\\vosk-model-ru-0.42 или ...\\work\\cache\\giga","E:\\Models\\vosk-model-ru-0.42 or ...\\work\\cache\\giga")}
          onChange={e=>{setCustomPath(e.target.value);setCustomNote("")}}/>
      </label>
      <div className="actions">
        <button disabled={!desktop} onClick={()=>void browseModel()}>{t("Обзор…","Browse…")}</button>
        <button disabled={!desktop||!customPath.trim()} onClick={()=>void applyCustom()}>{t("Заменить модель","Use this model")}</button>
        {customNote && <small role="status">{customNote}</small>}
      </div>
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

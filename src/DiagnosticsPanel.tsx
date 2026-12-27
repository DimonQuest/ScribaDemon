import {useEffect, useState} from "react";
import {invoke} from "@tauri-apps/api/core";
import {report,type Metrics} from "./diagnostics";

export function Diagnostics({t}:{t:(ru:string,en:string)=>string}) {
  const [data,setData]=useState<ReturnType<typeof report>>();
  const [preview,setPreview]=useState("");
  useEffect(()=>{
    let mounted=true;
    async function refresh(){
      try {
        const sample=await invoke<Metrics>("diagnostics");
        if(mounted) setData(report(sample));
      } catch {
        if(mounted) setData(undefined);
      }
    }
    void refresh();
    const timer=setInterval(refresh,2000);
    return ()=>{mounted=false;clearInterval(timer)};
  },[]);
  const unavailable=t("Нет данных","Unavailable");
  if(!data) return <p>{unavailable}</p>;
  const mic={recording:t("Запись","Recording"),testing:t("Проверка","Testing"),off:t("Выключен","Off")};
  const items=[
    [t("Микрофон","Microphone"),data.microphone ? mic[data.microphone] : unavailable],
    [t("Движок и устройство","Engine and device"),data.engine+" · "+data.device],
    [t("RAM процесса","Process RAM"),data.ramMiB===null ? unavailable : data.ramMiB+" MiB"],
    ["VRAM",unavailable],
    [t("Скорость обработки","Processing speed"),data.speed===null ? unavailable : data.speed+"×"],
    [t("Последняя задержка","Last latency"),data.latencyMs===null ? unavailable : data.latencyMs+t(" мс"," ms")]
  ];
  return <>
    <div className="grid">{items.map(([name,value])=><section key={name}><span>{name}<small>{value}</small></span></section>)}</div>
    <p>{t("Задержка измеряется от остановки до получения текста. Скорость — длительность записи, делённая на задержку. RAM учитывает только основной процесс.",
      "Latency runs from stop to transcript. Speed is recording length divided by latency. RAM covers the main process only.")}</p>
    <section>
      <button onClick={()=>setPreview(JSON.stringify(data,null,2))}>{t("Подготовить отчёт для GitHub Issues","Prepare GitHub Issues report")}</button>
      {preview && <><p>{t("Скопируйте снимок вручную. Ничего не отправлено. Значение null означает отсутствие данных.",
        "Copy the snapshot manually. Nothing was sent. Null means unavailable.")}</p>
        <textarea readOnly rows={11} style={{width:"100%"}} aria-label="GitHub Issues" value={preview} onFocus={e=>e.target.select()}/></>}
    </section>
  </>;
}

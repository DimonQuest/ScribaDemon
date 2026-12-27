export function retention(raw:string|null) {
  if(raw==="always") return null;
  const minutes=Number(raw);
  return raw!==null && [0,1,5,15,30].includes(minutes) ? minutes : 5;
}
export function liteModel(name:string,installed:{name:string;managed:boolean;path:string}[],busy:boolean) {
  return busy ? undefined : installed.find(row=>row.managed && row.name===name)?.path;
}

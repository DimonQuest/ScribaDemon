import {spawn} from 'node:child_process';
import {createInterface} from 'node:readline';
import {readFileSync} from 'node:fs';
import {dirname,resolve,basename} from 'node:path';
import {cpus,release} from 'node:os';
import {createHash} from 'node:crypto';

const [, , manifest, config, count='30'] = process.argv;
const repeats = Number(count);
if (!manifest || !config || !Number.isSafeInteger(repeats) || repeats < 1)
  throw Error('Usage: node tools/bench/run.mjs clips.json engines.json [repeats]');
const load = path => JSON.parse(readFileSync(path,'utf8').replace(/^\uFEFF/,''));
const clips = load(manifest);
const engines = load(config);
if (!clips.length || !engines.length) throw Error('Empty manifest or engine list');
const words = text => text.normalize('NFC').toLowerCase().match(/[\p{L}\p{N}]+/gu) ?? [];

function distance(reference, actual) {
  let prev = Array.from({length: actual.length+1}, (_,i)=>i);
  for (const word of reference) {
    const row = [prev[0]+1];
    actual.forEach((value,i)=>row.push(Math.min(
      row[i]+1, prev[i+1]+1, prev[i]+Number(word!==value)
    )));
    prev = row;
  }
  return prev.at(-1);
}

async function measure(command, request, phase) {
  const started = performance.now();
  const child = spawn(command[0],command.slice(1),{windowsHide:true,stdio:['pipe','pipe','inherit']});
  const timer = setTimeout(()=>child.kill(),180000);
  const closed = new Promise(resolve=>child.once('close',resolve));
  let failure;
  child.on('error',err=>failure=err);
  child.stdin.on('error',err=>failure=err);
  const lines = createInterface({input:child.stdout})[Symbol.asyncIterator]();
  async function ask() {
    child.stdin.write(JSON.stringify(request)+'\n');
    const line = await lines.next();
    if (line.done) throw failure ?? Error('No response or timeout');
    const answer = JSON.parse(line.value);
    if (typeof answer.text!=='string') throw Error(answer.error ?? 'No text');
    return answer;
  }
  try {
    let start = started;
    if (phase==='warm') {
      await ask();
      start = performance.now();
    }
    const answer = await ask();
    return {...answer,ms:performance.now()-start};
  } finally {
    child.stdin.end();
    child.kill();
    await closed;
    clearTimeout(timer);
  }
}

function summarize(results,clip) {
  const times = results.map(r=>r.ms).sort((a,b)=>a-b);
  const ref = words(clip.reference);
  const terms = (clip.terms??[]).map(t=>words(t).join(' '));
  let errors=0,termErrors=0;
  for (const {text} of results) {
    const tokens=words(text);
    errors+=distance(ref,tokens);
    termErrors+=terms.filter(t=>!(' '+tokens.join(' ')+' ').includes(' '+t+' ')).length;
  }
  const peak = key=>results.every(r=>Number.isFinite(r[key])) ? Math.max(...results.map(r=>r[key])) : null;
  const mid=Math.floor(repeats/2);
  return {
    samples:repeats,
    medianMs:(times[mid]+times[Math.floor((repeats-1)/2)])/2,
    p95Ms:times[Math.ceil(.95*repeats)-1],
    ramMiB:peak('ramMiB'),vramMiB:peak('vramMiB'),
    wer:ref.length ? errors/(ref.length*repeats) : null,
    falseWords:ref.length ? null : errors,termErrors,termCount:terms.length*repeats
  };
}

const gaps=['ru','en','mixed','silence','noise'].filter(tag=>
  !clips.some(c=>c.language===tag || basename(c.path,'.wav')===tag));
const rows=[];
for (const clip of clips) {
  const path=resolve(dirname(manifest),clip.path);
  const wav=readFileSync(path);
  if (wav.length<=44 || wav.length%2 || wav.toString('ascii',0,4)!=='RIFF' ||
      wav.toString('ascii',8,16)!=='WAVEfmt ' || wav.readUInt32LE(16)!==16 ||
      wav.readUInt16LE(20)!==1 || wav.readUInt16LE(22)!==1 ||
      wav.readUInt32LE(24)!==16000 || wav.readUInt16LE(34)!==16 ||
      wav.toString('ascii',36,40)!=='data' || wav.readUInt32LE(40)!==wav.length-44)
    throw Error('Expected canonical 16000 Hz mono PCM16 WAV: '+clip.path);
  const durationSeconds=(wav.length-44)/32000;
  for (const {engine,version,model,device,languages,command} of engines) {
    const language=clip.language;
    const base={engine,model,version,device,language,clip:basename(path),durationSeconds,
      sha256:createHash('sha256').update(wav).digest('hex')};
    if (!languages.includes(language)) {
      rows.push({...base,skipped:'unsupported language'});
      continue;
    }
    for (const phase of ['cold','warm']) {
      try {
        const results=[];
        for(let i=0;i<repeats;i++) results.push(await measure(command,{path,language},phase));
        rows.push({...base,version:results[0].version??version,phase,...summarize(results,clip)});
      } catch (error) {
        rows.push({...base,phase,error:error.message});
        break;
      }
    }
  }
}
console.log(JSON.stringify({os:release(),cpu:cpus()[0]?.model,repeats,gaps,rows},null,2));

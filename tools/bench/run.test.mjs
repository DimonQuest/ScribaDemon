import {test} from 'node:test';
import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {mkdtempSync,writeFileSync,rmSync} from 'node:fs';
import {join} from 'node:path';
import {tmpdir} from 'node:os';
import {fileURLToPath} from 'node:url';

const cli = fileURLToPath(new URL('./run.mjs', import.meta.url));
const worker = "require('node:readline').createInterface({input:process.stdin}).on('line',()=>console.log(JSON.stringify({text:'Проверь, GitHub!'})))";
const cfg = {engine:'fixture',model:'test',version:'1',device:'cpu',languages:['ru','auto'],command:[process.execPath,'-e',worker]};
const clip = {path:'clip.wav',language:'ru',reference:'Проверь GitHub Иван',terms:['GitHub','Иван']};

function run(samples, engines=[cfg],rate=16000) {
  const dir=mkdtempSync(join(tmpdir(),'bench-'));
  try {
    const wav=Buffer.alloc(32044);
    wav.write('RIFF'); wav.writeUInt32LE(wav.length-8,4); wav.write('WAVEfmt ',8);
    wav.writeUInt32LE(16,16); wav.writeUInt16LE(1,20); wav.writeUInt16LE(1,22);
    wav.writeUInt32LE(rate,24); wav.writeUInt32LE(32000,28); wav.writeUInt16LE(2,32);
    wav.writeUInt16LE(16,34); wav.write('data',36); wav.writeUInt32LE(32000,40);
    writeFileSync(join(dir,'clip.wav'),wav);
    const files=[samples,engines].map((data,i)=>{
      const file=join(dir,i+'.json'); writeFileSync(file,JSON.stringify(data)); return file;
    });
    const result=spawnSync(process.execPath,[cli,...files,'2'],{encoding:'utf8',timeout:20000});
    if (rate!==16000) return result; assert.equal(result.status,0,result.stderr);
    return JSON.parse(result.stdout);
  } finally { rmSync(dir,{recursive:true,force:true}); }
}

test('raw recognition is scored separately for fresh and warmed workers',()=>{
  const report=run([clip]);
  for (const phase of ['cold','warm']) {
    const row=report.rows.find(r=>r.phase===phase);
    assert.equal(row.wer,1/3);
    assert.equal(row.termErrors,2);
    assert.equal(row.samples,2);
    assert.ok(row.p95Ms>=row.medianMs && row.medianMs>0);
    assert.equal(row.durationSeconds,1);
    assert.equal(row.vramMiB,null);
  }
  assert.ok(report.gaps.includes('mixed'));
});
test('unsupported languages, failed engines and silence stay visible',()=>{
  const report=run([{...clip,language:'mixed'}, {...clip,language:'auto',reference:'',terms:[]}],
    [{...cfg,command:['missing-program-scribademon']},cfg]);
  assert.ok(report.rows.some(r=>r.skipped==='unsupported language'));
  assert.ok(report.rows.some(r=>r.error));
  const ok=report.rows.filter(r=>r.samples);
  assert.equal(ok.length,2);
  assert.equal(ok[0].wer,null);
  assert.equal(ok[0].falseWords,4);
});

test('invalid sample rates are rejected before recording misleading timing',()=>{
  const result=run([clip],[cfg],8000);
  assert.notEqual(result.status,0);
  assert.match(result.stderr,/16000/);
});

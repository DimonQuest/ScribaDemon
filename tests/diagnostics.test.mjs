import {test} from "node:test";
import assert from "node:assert/strict";
import {report} from "../src/diagnostics.ts";

test("GitHub report contains only allowlisted metrics and no identifying data",()=>{
 const sample={mic:"recording",ram:10485760,ms:2000,duration:8000,model:"C:/Users/secret",audio:"secret",text:"secret",token:"secret",user:"secret"};
 assert.deepEqual(report(sample),{microphone:"recording",engine:"Vosk",device:"CPU",ramMiB:10,vramMiB:null,speed:4,latencyMs:2000});
});

test("incorrectly typed or missing metrics never expose strings or invent speed",()=>{
 const sample={mic:"secret",ram:null,ms:"secret",duration:0};
 assert.deepEqual(report(sample),{microphone:null,engine:"Vosk",device:"CPU",ramMiB:null,vramMiB:null,speed:null,latencyMs:null});
});

import {test} from 'node:test';
import assert from 'node:assert/strict';
import {retention} from '../src/profiles.ts';
test("default idle period is five minutes and zero releases immediately",()=>{
 assert.equal(retention(null),5);
 assert.equal(retention("0"),0);
 assert.equal(retention("always"),null);
 assert.equal(retention("15"),15);
 assert.equal(retention("-1"),5);
});
import {liteModel} from '../src/profiles.ts';
test("only activate verified matching models, after dictation ends",()=>{
 const installed=[{name:"ru",path:"models/ru",managed:true}];
 assert.equal(liteModel("ru",installed,false),"models/ru");
 assert.equal(liteModel("ru",installed,true),undefined);
 assert.equal(liteModel("en",installed,false),undefined);
 // Bundled models (unmanaged, but named) are usable as well.
 assert.equal(liteModel("ru",[{...installed[0],managed:false}],false),"models/ru");
});

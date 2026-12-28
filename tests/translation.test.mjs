import { test } from "node:test";
import assert from "node:assert/strict";
import { directionLabel, translationNotice } from "../src/translation.ts";

const t = (ru) => ru;

test("direction shows the chosen source and target languages for every case", () => {
  assert.equal(
    directionLabel({status:"translated", translated:true, speech:"ru", layout:"en", target:"en"}, t),
    "RU → EN"
  );
  assert.equal(
    directionLabel({status:"translated", translated:true, speech:"en", layout:"ru", target:"ru"}, t),
    "EN → RU"
  );
  assert.equal(
    directionLabel({status:"same-language", translated:false, speech:"ru", layout:"ru"}, t),
    "RU → RU"
  );
  assert.equal(
    directionLabel({status:"disabled", translated:false, speech:"ru", layout:"en"}, t),
    "RU → EN · перевод выключен"
  );
  assert.equal(
    directionLabel({status:"disabled", translated:false, speech:null, layout:null}, t),
    "Перевод выключен"
  );
  assert.equal(
    directionLabel({status:"unavailable", translated:false, speech:"ru", layout:"en"}, t),
    "RU → EN · перевод недоступен"
  );
  assert.equal(
    directionLabel({status:"translated", translated:false, speech:"ru", layout:"en"}, t),
    "RU → EN · перевод недоступен"
  );
  assert.equal(
    directionLabel({status:"unknown-layout", translated:false, speech:"ru"}, t),
    "Без перевода"
  );
  assert.equal(
    directionLabel({status:"expired", translated:false, speech:"ru", layout:"en"}, t),
    "RU → EN · сеанс завершён"
  );
});

test("every non-translated status keeps the source and explains why", () => {
  assert.equal(translationNotice({status:"translated", translated:true}, t), "");
  for (const status of [
    "disabled", "same-language", "unknown-language", "unknown-layout", "expired",
    "missing", "invalid", "unsupported", "too_long", "incomplete", "bad_request", "unavailable",
    "external_config", "external_network", "external_auth", "external_http", "external_response"
  ]) {
    const message = translationNotice({status, translated:false}, t);
    assert.match(message, /исходный текст|оставлен|не нужен/, status);
  }
  assert.match(translationNotice({status:"missing"}, t), /Модель перевода не установлена/);
  assert.match(translationNotice({status:"invalid"}, t), /повреждён/);
  assert.match(translationNotice({status:"unavailable"}, t), /Переводчик недоступен/);
  assert.match(translationNotice({status:"external_network"}, t), /Внешний API недоступен/);
  assert.match(translationNotice({status:"external_auth"}, t), /отклонил ключ/);
  assert.match(translationNotice({status:"external_config"}, t), /Проверьте адрес и модель/);
});

import test from "node:test";
import assert from "node:assert/strict";
import {createRequire} from "node:module";
import {buildSync} from "esbuild";

const disk={
  kind:"disk",severity:"warning",title:"Disk space is running low",
  body:"Only 8.0 GB free of 500 GB. Find and remove caches, downloads, or generated files.",
  action:"cleanup",thresholdBytes:10*1024**3,totalBytes:500*1024**3,availableBytes:8*1024**3,
  swapUsedBytes:null,swapFileBytes:null,swapFiles:0,
};
const swap={
  kind:"swap",severity:"critical",title:"Swap is taking a lot of disk",
  body:"macOS is holding 4.0 GB of swap files on disk. Save your work, then restart to release it.",
  action:"restart",thresholdBytes:2*1024**3,totalBytes:500*1024**3,availableBytes:null,
  swapUsedBytes:4*1024**3,swapFileBytes:4*1024**3,swapFiles:3,
};

function render(alerts){
  const {outputFiles}=buildSync({stdin:{contents:`import {renderToStaticMarkup} from "react-dom/server";import {CapacityAlertBanners} from "./src/components/capacity-alerts";export function render(alerts){return renderToStaticMarkup(<CapacityAlertBanners alerts={alerts} onOpenSpace={()=>{}} onDismiss={()=>{}}/>)};`,loader:"tsx",resolveDir:new URL("..",import.meta.url).pathname},bundle:true,platform:"node",format:"cjs",jsx:"automatic",alias:{"@":new URL("../src",import.meta.url).pathname},write:false});
  const module={exports:{}};new Function("require","module","exports",outputFiles[0].text)(createRequire(import.meta.url),module,module.exports);
  return module.exports.render(alerts);
}

test("low disk alert offers cleanup and announces itself",()=>{
  const html=render([disk]);
  assert.match(html,/role="alert"/);
  assert.match(html,/Disk space is running low/);
  assert.match(html,/Find space/);
  assert.match(html,/Dismiss Disk space is running low/);
  assert.doesNotMatch(html,/How to fix/);
});

test("swap alert explains restart instead of offering deletion",()=>{
  const html=render([swap]);
  assert.match(html,/Swap is taking a lot of disk/);
  assert.match(html,/How to fix/);
  assert.match(html,/restart/);
  assert.doesNotMatch(html,/Find space/);
});

test("no alerts render no empty banner",()=>{
  assert.equal(render([]),"");
});

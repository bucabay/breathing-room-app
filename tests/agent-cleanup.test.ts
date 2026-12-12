import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { cleanupMode, defaultCleanupRequest, pendingCleanupActions, type AgentCleanupRun } from "../src/lib/agent-cleanup.ts";
test("manual cleanup and scheduled AI care send the same discovery request",()=>{
  const rust=readFileSync(new URL("../src-tauri/src/cleanup_session.rs",import.meta.url),"utf8");
  const scheduled=rust.match(/DEFAULT_CLEANUP_REQUEST:&str="([^"]+)"/)?.[1];
  assert.equal(defaultCleanupRequest,scheduled);
});
test("old plans retain command/permission authority and attempted actions cannot be selected again",()=>{
  const action={id:"command",title:"cache",reason:"fixture",impact:"download",kind:"command" as const,paths:["/fixture"],command:["npm","cache","clean"],estimatedBytes:100};
  const run={actions:[action,{...action,id:"trash",kind:"trash" as const,command:[]}],outcomes:[{id:"command",ok:false,detail:"interrupted"}]} as AgentCleanupRun;
  assert.equal(cleanupMode(action),"command");assert.equal(cleanupMode(run.actions[1]),"permission");assert.deepEqual(pendingCleanupActions(run).map(action=>action.id),["trash"]);
});

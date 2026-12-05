import assert from "node:assert/strict";
import test from "node:test";
import { filterProviders, sessionTree } from "../src/state/providers.ts";

test("running tools are distinct from active tasks and missing CPU sorts last", () => {
  const tool = (id, taskStatus, processStatus, cpuPercent) => ({
    id,
    name: id,
    installation: "installed",
    taskStatus,
    processStatus,
    resources: cpuPercent === null ? null : { cpuPercent },
  });
  const entries = [
    tool("idle", "idle", "running", 4),
    tool("active", "active", "running", 1),
    tool("unknown", "unknown", "unknown", null),
  ];
  assert.deepEqual(
    filterProviders(entries, "running", "cpu").map((tool) => tool.id),
    ["idle", "active"],
  );
  assert.deepEqual(
    filterProviders(entries, "active", "cpu").map((tool) => tool.id),
    ["active"],
  );
  assert.equal(filterProviders(entries, "all", "cpu").at(-1).id, "unknown");
});

test("the session tree keeps parent relationships without recursing through cycles", () => {
  const root = { id: "root", parentId: null };
  const child = { id: "child", parentId: "root" };
  const orphan = { id: "orphan", parentId: "missing" };
  const a = { id: "a", parentId: "b" };
  const b = { id: "b", parentId: "a" };
  const tree = sessionTree([root, child, orphan, a, b]);
  assert.deepEqual(
    tree.map((node) => node.session.id),
    ["root", "orphan", "a", "b"],
  );
  assert.equal(tree[0].children[0].session.id, "child");
  assert.equal(tree[2].children.length, 0);
});

// tokens.css (Settings' fallback tokens) must be what scripts/settings-tokens.mjs makes now.
import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { tokensCss } from "../../scripts/settings-tokens.mjs";

test("tokens.css is up to date with the kit and the fallback seeds", async () => {
  const have = readFileSync(fileURLToPath(new URL("../../app/ui/tokens.css", import.meta.url)), "utf8");
  assert.equal(have, await tokensCss(), "run: node scripts/settings-tokens.mjs");
});

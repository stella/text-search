import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";

const workflow = readFileSync(
  new URL("../.github/workflows/release.yml", import.meta.url),
  "utf8",
);

const readJob = (name: string) => {
  const marker = `  ${name}:\n`;
  const start = workflow.indexOf(marker);

  expect(start).not.toBe(-1);

  const bodyStart = start + marker.length;
  const remainder = workflow.slice(bodyStart);
  const nextJob = remainder.search(/^  [A-Za-z_][A-Za-z0-9_-]*:\n/m);

  return nextJob === -1
    ? workflow.slice(start)
    : workflow.slice(start, bodyStart + nextJob);
};

test("builds packages without npm publishing credentials", () => {
  const verify = readJob("verify");
  const pack = readJob("pack");

  expect(verify).toContain("persist-credentials: false");
  expect(pack).toContain("persist-credentials: false");
  expect(verify).toContain("node-version-file: .node-version");
  expect(pack).toContain("node-version-file: .node-version");
  expect(verify).toContain("bun-version-file: package.json");
  expect(pack).toContain("bun-version-file: package.json");
  expect(pack).toContain(
    'npm install --global --ignore-scripts "@cyclonedx/cdxgen@${CDXGEN_VERSION}"',
  );
  expect(pack).toContain("permissions:\n      contents: read");
  expect(pack).not.toContain("contents: write");
  expect(pack).not.toContain("id-token: write");
});

test("delegates synchronized publishing with the guarded release contract", () => {
  const finalize = readJob("finalize");

  expect(finalize).toContain(
    "github.ref == 'refs/heads/main'\n      && (needs.preflight.outputs.already-released != 'true'",
  );
  expect(finalize).toMatch(
    /uses: stella\/\.github\/\.github\/workflows\/npm-version-finalize\.yml@[0-9a-f]{40}\n/,
  );
  expect(finalize).toContain(
    "permissions:\n      contents: write\n      id-token: write",
  );
  expect(finalize).not.toContain("pull-requests: write");
  expect(finalize).not.toContain("secrets: inherit");
  expect(finalize).not.toContain("CHANGELOG_APP_ID");
  expect(finalize).not.toContain("update-changelog");
});

test("forwards release app credentials to every finalizer", () => {
  const jobs = workflow.matchAll(/^  ([A-Za-z_][A-Za-z0-9_-]*):\n/gm);
  const finalizers = [...jobs]
    .map(([, name]) => {
      if (name === undefined) throw new TypeError("Expected a job name");
      return readJob(name);
    })
    .filter((job) => job.includes("npm-version-finalize.yml@"));

  expect(finalizers.length).toBeGreaterThan(0);
  for (const finalizer of finalizers) {
    expect(finalizer).toContain(
      "RELEASE_APP_ID: ${{ secrets.RELEASE_APP_ID }}",
    );
    expect(finalizer).toContain(
      "RELEASE_APP_PRIVATE_KEY: ${{ secrets.RELEASE_APP_PRIVATE_KEY }}",
    );
  }
});

test("uses the finalizer pin required by the release policy caller", () => {
  const policy = readFileSync(
    new URL("../.github/workflows/release-policy.yml", import.meta.url),
    "utf8",
  );
  const policyUse = policy.match(
    /uses: stella\/\.github\/\.github\/workflows\/release-policy\.yml@([0-9a-f]{40})/u,
  );
  const pin = policyUse?.at(1);
  if (pin === undefined)
    throw new Error("Release policy must use an immutable shared pin");
  expect(readJob("finalize")).toContain(`npm-version-finalize.yml@${pin}`);
});

test("the release reconciler checks the packages the release publishes", () => {
  const reconcile = readFileSync(
    new URL("../.github/workflows/npm-release-reconcile.yml", import.meta.url),
    "utf8",
  ).replaceAll("\r\n", "\n");
  const packageFiles = (source: string) =>
    [...source.matchAll(/package-files: \|\n((?: {8}\S.*\n)+)/gu)].map(
      ([, list]) => list,
    );
  const [reconciled, ...extra] = packageFiles(reconcile);
  expect(reconciled).toBeDefined();
  expect(extra).toEqual([]);
  // Preflight and the finalizer.
  const released = packageFiles(workflow.replaceAll("\r\n", "\n"));
  expect(released).toHaveLength(2);
  for (const list of released) expect(list).toBe(reconciled);
  const pin = reconcile.match(
    /uses: stella\/\.github\/\.github\/workflows\/npm-release-reconcile\.yml@([0-9a-f]{40})\n/u,
  )?.[1];
  const finalizerPin = readJob("finalize").match(
    /uses: stella\/\.github\/\.github\/workflows\/npm-version-finalize\.yml@([0-9a-f]{40})\n/u,
  )?.[1];
  expect(pin).toBeDefined();
  expect(pin).toBe(finalizerPin);
  const releaseAppSecrets = (source: string) =>
    [
      ...source.matchAll(
        /^ {6}(RELEASE_APP_(?:ID|PRIVATE_KEY)): (\$\{\{ secrets\.[A-Z0-9_]+ \}\})$/gmu,
      ),
    ].map(([, name, value]) => `${name}=${value}`);
  expect(releaseAppSecrets(reconcile)).toHaveLength(2);
  expect(releaseAppSecrets(reconcile)).toEqual(
    releaseAppSecrets(readJob("finalize")),
  );
});

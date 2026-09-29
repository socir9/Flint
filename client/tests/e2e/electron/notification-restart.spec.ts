import path from "node:path";
import { mkdir, writeFile } from "node:fs/promises";

import {
  _electron as electron,
  expect,
  test,
  type ElectronApplication,
  type Page,
} from "@playwright/test";

import {
  resolveNotificationMode,
  type NotificationPolicy,
} from "../../../src/renderer/domain/notifications";

const root = path.resolve(import.meta.dirname, "../../..");
const storageKey = "orbitchat.notification-policies.v1";

interface ElectronRun {
  application: ElectronApplication;
  process: ReturnType<ElectronApplication["process"]>;
  page: Page;
}

async function launchHiddenElectron(userDataPath: string): Promise<ElectronRun> {
  const environment = { ...process.env };
  delete environment.ELECTRON_RUN_AS_NODE;
  const application = await electron.launch({
    cwd: root,
    chromiumSandbox: true,
    args: ["."],
    env: {
      ...environment,
      CI: "1",
      ELECTRON_TEST_MODE: "1",
      ORBITCHAT_TEST_TRAY: "0",
      PLAYWRIGHT_HTML_OPEN: "never",
      ORBITCHAT_TEST_USER_DATA: userDataPath,
    },
  });
  const childProcess = application.process();
  const page = await application.firstWindow();
  await page.waitForLoadState("domcontentloaded");
  await expect
    .poll(() =>
      application.evaluate(({ BrowserWindow }) => BrowserWindow.getAllWindows()[0]?.isVisible()),
    )
    .toBe(false);
  return { application, process: childProcess, page };
}

async function signInSyntheticAccount(run: ElectronRun): Promise<void> {
  const usernameField = run.page.getByLabel("Email or username");
  await run.page.evaluate(() => {
    window.location.hash = "#/auth";
  });
  const signedInHeading = run.page.getByRole("heading", { name: /All friends/u });
  await expect(usernameField.or(signedInHeading)).toBeVisible();
  if (!(await usernameField.isVisible())) return;
  await usernameField.fill("ada");
  await run.page.getByLabel("Password", { exact: true }).fill("orbit-demo");
  await run.page.locator(".auth-submit").click();
  await expect(run.page.getByRole("heading", { name: /All friends/u })).toBeVisible();
}

async function openNotificationSettings(run: ElectronRun): Promise<void> {
  await run.page.getByRole("link", { name: "Settings" }).click();
  await run.page.getByRole("link", { name: "Notifications" }).click();
  await expect(run.page.getByRole("heading", { name: "Notifications", exact: true })).toBeVisible();
}

async function readStoredPolicies(run: ElectronRun): Promise<Record<string, NotificationPolicy>> {
  return run.page.evaluate((key) => {
    const serialized = localStorage.getItem(key);
    return serialized ? (JSON.parse(serialized) as Record<string, NotificationPolicy>) : {};
  }, storageKey);
}

async function chooseDmSource(run: ElectronRun): Promise<string> {
  const sourceSelect = run.page.getByLabel("Notification source");
  const options = await sourceSelect.locator("option").evaluateAll((elements) =>
    elements.map((element) => ({
      label: element.textContent?.trim() ?? "",
      value: (element as HTMLOptionElement).value,
    })),
  );
  const source = options.find((option) => option.value.startsWith("dm:"));
  if (!source) throw new Error("The synthetic account has no DM notification source");
  await sourceSelect.selectOption(source.value);
  return source.value;
}

async function quitCleanly(run: ElectronRun): Promise<void> {
  if (run.process.exitCode !== null) return;
  await run.application.evaluate(({ app }) => app.quit()).catch(() => undefined);
  await expect.poll(() => run.process.exitCode, { timeout: 10_000 }).toBe(0);
}

test("temporary DM mute persists through two clean Electron process lifecycles", async ({
  browserName,
}, testInfo) => {
  void browserName;
  const userDataPath = testInfo.outputPath("persistent-user-data");
  await mkdir(userDataPath, { recursive: true });
  const controlledStart = Date.now() + 60_000;
  const expectedExpiry = controlledStart + 3_600_000;
  const runs: ElectronRun[] = [];
  let accountId = "";
  let source = "";

  try {
    const firstRun = await launchHiddenElectron(userDataPath);
    runs.push(firstRun);
    await signInSyntheticAccount(firstRun);
    await openNotificationSettings(firstRun);
    source = await chooseDmSource(firstRun);
    await firstRun.page.getByRole("checkbox", { name: "Desktop notifications" }).check();
    await firstRun.page.getByLabel("Notify for").selectOption("mentions");
    await firstRun.page.evaluate((timestamp) => {
      Date.now = () => timestamp;
    }, controlledStart);
    await firstRun.page.getByRole("button", { name: "Mute for 1 hour" }).click();
    await expect(firstRun.page.locator(".notification-mute-status")).toContainText("Muted until");

    const firstPolicies = await readStoredPolicies(firstRun);
    const accounts = Object.keys(firstPolicies);
    if (accounts.length !== 1)
      throw new Error("Expected exactly one synthetic notification account");
    accountId = accounts[0]!;
    expect(firstPolicies[accountId]).toMatchObject({
      enabled: true,
      mode: "all",
      overrides: { [source]: "mentions" },
      mutes: { [source]: { until: expectedExpiry } },
    });
    const firstPid = firstRun.process.pid;
    await quitCleanly(firstRun);

    const secondRun = await launchHiddenElectron(userDataPath);
    runs.push(secondRun);
    expect(secondRun.process.pid).not.toBe(firstPid);
    await signInSyntheticAccount(secondRun);
    await openNotificationSettings(secondRun);
    await secondRun.page.getByLabel("Notification source").selectOption(source);
    await expect(secondRun.page.getByLabel("Notify for")).toHaveValue("mentions");
    await expect(
      secondRun.page.getByRole("checkbox", { name: "Desktop notifications" }),
    ).toBeChecked();
    await expect(secondRun.page.locator(".notification-mute-status")).toContainText("Muted until");

    const restoredPolicies = await readStoredPolicies(secondRun);
    const restoredPolicy = restoredPolicies[accountId];
    expect(restoredPolicy).toMatchObject({
      enabled: true,
      mode: "all",
      overrides: { [source]: "mentions" },
      mutes: { [source]: { until: expectedExpiry } },
    });
    const conversationId = source.slice("dm:".length);
    expect(
      resolveNotificationMode(
        restoredPolicy!,
        { id: conversationId, muted: false },
        expectedExpiry - 1,
      ),
    ).toBe("none");
    expect(
      resolveNotificationMode(
        restoredPolicy!,
        { id: conversationId, muted: false },
        expectedExpiry + 1,
      ),
    ).toBe("mentions");

    await secondRun.page.evaluate((timestamp) => {
      Date.now = () => timestamp;
    }, expectedExpiry + 1);
    await secondRun.page.getByRole("link", { name: "Appearance" }).click();
    await secondRun.page.getByRole("link", { name: "Notifications" }).click();
    await secondRun.page.getByLabel("Notification source").selectOption(source);
    await expect(secondRun.page.locator(".notification-mute-status")).toHaveCount(0);
    expect(
      resolveNotificationMode(
        restoredPolicy!,
        { id: conversationId, muted: false },
        expectedExpiry + 1,
      ),
    ).toBe("mentions");
    await quitCleanly(secondRun);

    await writeFile(
      testInfo.outputPath("notification-restart-evidence.json"),
      JSON.stringify(
        {
          result: "PASS",
          userDataDirectoryReused: true,
          separateProcessPids: [firstPid, secondRun.process.pid],
          cleanExitCodes: [firstRun.process.exitCode, secondRun.process.exitCode],
          accountId,
          source,
          expiry: expectedExpiry,
          restoredBeforeExpiry: true,
          resolverResultBeforeExpiry: "none",
          resolverResultAfterControlledExpiry: "mentions",
          modeAndOverridePreserved: true,
        },
        null,
        2,
      ),
    );
  } finally {
    for (const run of runs) {
      if (run.process.exitCode === null) await run.application.close().catch(() => undefined);
    }
  }
});
